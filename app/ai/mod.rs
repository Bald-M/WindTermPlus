//! Command generation and prediction. Nothing here touches a PTY: results are
//! plain suggestions that the interface shows for the user to accept.
pub(crate) mod context;
pub(crate) mod correction;
pub(crate) mod credentials;
pub(crate) mod history;
mod http;
pub(crate) mod prediction;
pub(crate) mod provider;
pub(crate) mod safety;
mod shortcut;

use crate::language::UiError;
use eframe::egui;
pub use provider::Service;
use serde::{Deserialize, Serialize};
pub(crate) use shortcut::Shortcut;
use std::{
    future::Future,
    sync::{
        OnceLock,
        mpsc::{self, Receiver, TryRecvError},
    },
};

/// Preferences for the assistant. API keys live in the system credential store.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub enabled: bool,
    pub service: Service,
    pub base_url: String,
    pub model: String,
    /// Seconds.
    pub timeout: u16,
    /// Milliseconds without typing before a model is asked for a prediction.
    pub delay: u16,
    pub generation: bool,
    pub history_prediction: bool,
    pub spell_check: bool,
    pub underline_errors: bool,
    pub correction_tab: bool,
    pub check_subcommands: bool,
    pub check_options: bool,
    pub semantic_check: bool,
    pub correction_delay: u16,
    pub correction_sensitivity: u8,
    pub ignored_commands: String,
    /// Also match the local shell's own history file. It is never sent anywhere.
    pub shell_history: bool,
    pub local_prediction: bool,
    pub local_url: String,
    pub local_model: String,
    pub cloud_prediction: bool,
    pub share_context: bool,
    pub confirm_risky: bool,
    pub shell_integration: bool,
    pub prefix: String,
    pub open_key: String,
    pub next_key: String,
    pub previous_key: String,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            service: Service::OpenAi,
            base_url: Service::OpenAi.base_url().into(),
            model: String::new(),
            timeout: 30,
            delay: 500,
            generation: true,
            history_prediction: true,
            spell_check: true,
            underline_errors: true,
            correction_tab: true,
            check_subcommands: true,
            check_options: false,
            semantic_check: false,
            correction_delay: 300,
            correction_sensitivity: 1,
            ignored_commands: String::new(),
            shell_history: true,
            local_prediction: false,
            local_url: Service::Ollama.base_url().into(),
            local_model: String::new(),
            cloud_prediction: false,
            share_context: false,
            confirm_risky: true,
            shell_integration: true,
            prefix: "#".into(),
            open_key: if cfg!(target_os = "macos") {
                "Cmd+I"
            } else {
                "Ctrl+Shift+I"
            }
            .into(),
            next_key: "Alt+Down".into(),
            previous_key: "Alt+Up".into(),
        }
    }
}

impl AiSettings {
    pub(crate) fn normalize(&mut self) {
        self.timeout = self.timeout.clamp(3, 300);
        self.correction_delay = self.correction_delay.clamp(100, 5000);
        self.correction_sensitivity = self.correction_sensitivity.min(2);
        self.delay = self.delay.clamp(100, 5000);
    }

    pub(crate) fn configured(&self) -> bool {
        !self.model.trim().is_empty() && provider::normalize(&self.base_url).is_ok()
    }

    pub(crate) fn endpoint(&self) -> Result<provider::Endpoint, UiError> {
        provider::Endpoint::new(self.service, &self.base_url, &self.model, self.timeout)
    }

    /// The on-device model used for predictions. A remote address is refused here,
    /// because sending input off the machine has its own switch.
    pub(crate) fn local_endpoint(&self) -> Result<provider::Endpoint, UiError> {
        let endpoint = provider::Endpoint::new(
            Service::Custom,
            &self.local_url,
            &self.local_model,
            self.timeout,
        )?;
        if !provider::is_loopback(&endpoint.base) {
            return Err(UiError::new(
                "The local model address must be on this computer",
                "本地模型地址必须指向本机",
            ));
        }
        Ok(endpoint)
    }

    pub(crate) fn validate(&self) -> Result<(), UiError> {
        if self.prefix.chars().count() > 1
            || self
                .prefix
                .chars()
                .any(|c| c.is_alphanumeric() || c.is_whitespace() || c.is_control())
        {
            return Err(UiError::new(
                "The prefix must be a single symbol, or empty to turn it off",
                "前缀须为单个符号，留空则关闭",
            ));
        }
        let mut keys = Vec::new();
        for key in [&self.open_key, &self.next_key, &self.previous_key] {
            let key = Shortcut::parse(key).ok_or_else(|| {
                UiError::new(
                    "Use a shortcut such as Cmd+I or Alt+Down",
                    "快捷键格式应类似 Cmd+I 或 Alt+Down",
                )
                .with_detail(key)
            })?;
            if keys.contains(&key) {
                return Err(UiError::new(
                    "Each shortcut must be different",
                    "快捷键不能重复",
                ));
            }
            keys.push(key);
        }
        // Validate only what is in use, so an unrelated change can be saved.
        if !self.base_url.trim().is_empty() {
            provider::normalize(&self.base_url)?;
        }
        if self.local_prediction && !self.local_model.trim().is_empty() {
            self.local_endpoint()?;
        }
        Ok(())
    }
}

pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("assistant")
            .enable_all()
            .build()
            .expect("assistant runtime")
    })
}

/// A background request. Dropping it cancels the request and discards the result.
pub(crate) struct Job<T> {
    result: Receiver<Result<T, UiError>>,
    task: tokio::task::AbortHandle,
}

impl<T: Send + 'static> Job<T> {
    pub fn start(
        ctx: &egui::Context,
        work: impl Future<Output = Result<T, UiError>> + Send + 'static,
    ) -> Self {
        let (tx, result) = mpsc::channel();
        let ctx = ctx.clone();
        let task = runtime().spawn(async move {
            let _ = tx.send(work.await);
            ctx.request_repaint();
        });
        Self {
            result,
            task: task.abort_handle(),
        }
    }

    pub fn poll(&self) -> Option<Result<T, UiError>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(UiError::new(
                "The request ended unexpectedly",
                "请求意外中止",
            ))),
        }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Run blocking work, such as a credential lookup, off the interface thread.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, UiError> + Send + 'static,
) -> Result<T, UiError> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| Err(UiError::new("The request failed", "请求失败")))
}

#[cfg(test)]
pub(crate) mod mock;

#[cfg(test)]
mod tests;
