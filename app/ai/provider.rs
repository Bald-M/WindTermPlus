use super::{credentials::Secret, http::HttpProvider};
use crate::language::UiError;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::{future::Future, pin::Pin, time::Duration};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    #[default]
    OpenAi,
    Anthropic,
    DeepSeek,
    VolcengineArk,
    Qwen,
    Zhipu,
    Ollama,
    LmStudio,
    Custom,
}

impl Service {
    pub(crate) const ALL: [Self; 9] = [
        Self::OpenAi,
        Self::Anthropic,
        Self::DeepSeek,
        Self::VolcengineArk,
        Self::Qwen,
        Self::Zhipu,
        Self::Ollama,
        Self::LmStudio,
        Self::Custom,
    ];

    pub(crate) fn label(self, lang: crate::Language) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Anthropic (Claude)",
            Self::DeepSeek => "DeepSeek",
            Self::VolcengineArk => lang.pick("Volcengine Ark", "火山引擎（方舟）"),
            Self::Qwen => lang.pick("Qwen", "通义千问"),
            Self::Zhipu => lang.pick("Zhipu AI", "智谱 AI"),
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::Custom => lang.pick("OpenAI-compatible", "自定义（OpenAI 兼容）"),
        }
    }

    pub(crate) fn base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com/v1",
            Self::DeepSeek => "https://api.deepseek.com/v1",
            Self::VolcengineArk => "https://ark.cn-beijing.volces.com/api/v3",
            Self::Qwen => "https://dashscope.aliyuncs.com/compatible-mode/v1",
            Self::Zhipu => "https://open.bigmodel.cn/api/paas/v4",
            Self::Ollama => "http://localhost:11434/v1",
            Self::LmStudio => "http://localhost:1234/v1",
            Self::Custom => "",
        }
    }
}

/// The canonical form of a base URL. It is also the credential's account name,
/// so a key can only be found again for the exact address it was saved for.
pub(crate) fn normalize(text: &str) -> Result<String, UiError> {
    let invalid = || {
        UiError::new(
            "Enter an http(s) API address without a user name or query",
            "请填写 http(s) 接口地址，不含用户名和查询参数",
        )
    };
    let mut url = Url::parse(text.trim()).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(invalid());
    }
    let path = url.path().trim_end_matches('/');
    let path = path.strip_suffix("/chat/completions").unwrap_or(path);
    let path = path.to_owned();
    url.set_path(&path);
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

pub(crate) fn is_loopback(base: &str) -> bool {
    Url::parse(base).is_ok_and(|url| {
        url.host_str().is_some_and(|host| {
            host == "localhost"
                || host
                    .trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback())
        })
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Endpoint {
    pub service: Service,
    pub base: String,
    pub model: String,
    pub timeout: Duration,
}

impl Endpoint {
    pub fn new(service: Service, base: &str, model: &str, timeout: u16) -> Result<Self, UiError> {
        Ok(Self {
            service,
            base: normalize(base)?,
            model: model.trim().into(),
            timeout: Duration::from_secs(timeout.into()),
        })
    }
}

pub(crate) type Reply<T> = Pin<Box<dyn Future<Output = Result<T, UiError>> + Send>>;

/// Operations shared by command generation, prediction and service settings.
pub(crate) trait Provider: Send + Sync {
    fn complete(&self, system: &str, user: &str) -> Reply<String>;
    fn models(&self) -> Reply<Vec<String>>;
}

pub(crate) fn connect(
    endpoint: Endpoint,
    key: Option<Secret>,
) -> Result<Box<dyn Provider>, UiError> {
    if key.is_some() && endpoint.base.starts_with("http:") && !is_loopback(&endpoint.base) {
        return Err(UiError::new(
            "An API key is only sent over HTTPS. Use an https address or delete the key",
            "API Key 只会通过 HTTPS 发送，请改用 https 地址或删除 Key",
        ));
    }
    Ok(Box::new(HttpProvider::new(endpoint, key)?))
}
