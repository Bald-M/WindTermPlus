use super::*;
use crate::{
    AiSettings, Service,
    ai::{
        Job, blocking,
        credentials::{Secret, Shared},
        provider::{self, connect},
    },
    language::UiError,
};
use controls::Sheet;

pub(super) const HEIGHT: f32 = 1494.;

/// State of the assistant page that is not a setting. The typed key stays here
/// until it is applied, and is never part of `Settings`.
pub(in crate::ui) struct AssistantForm {
    vault: Shared,
    key: String,
    reveal: bool,
    /// The address that `key` and `stored` belong to.
    base: Option<String>,
    stored: Option<bool>,
    lookup: Option<Job<bool>>,
    models: Vec<String>,
    listing: Option<Job<Vec<String>>>,
    test: Option<Job<std::time::Duration>>,
    result: Option<Result<String, String>>,
    removal: Option<Job<()>>,
    /// Settings to save once their key is stored.
    saving: Option<(Job<()>, Box<Settings>)>,
}

fn key_id() -> egui::Id {
    egui::Id::new("assistant-key")
}

impl AssistantForm {
    pub fn new(vault: Shared) -> Self {
        Self {
            vault,
            key: String::new(),
            reveal: false,
            base: None,
            stored: None,
            lookup: None,
            models: Vec::new(),
            listing: None,
            test: None,
            result: None,
            removal: None,
            saving: None,
        }
    }

    /// The text field keeps undo snapshots of the key outside this form.
    pub fn forget(ctx: &Context) {
        ctx.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(key_id()));
    }

    pub fn has_key(&self) -> bool {
        !self.key.trim().is_empty()
    }

    /// Store the typed key in the background. The credential store may ask the
    /// user for permission, which must not freeze the window.
    pub fn store_key(&mut self, ctx: &Context, cfg: &Settings) -> Result<(), UiError> {
        if let Some(key) = Secret::new(&self.key) {
            let endpoint = cfg.ai.endpoint()?;
            let base = endpoint.base.clone();
            // Refuse a key that could only travel unencrypted.
            connect(endpoint, Some(key.clone()))?;
            let vault = self.vault.clone();
            let job = Job::start(ctx, blocking(move || vault.set(&base, &key)));
            self.saving = Some((job, Box::new(cfg.clone())));
        }
        Ok(())
    }

    /// Whether the stored key is about to change. Two changes could finish in any order.
    pub fn is_busy(&self) -> bool {
        self.saving.is_some() || self.removal.is_some()
    }

    /// The settings that may be saved now, or why their key was not stored.
    pub fn saved(&mut self) -> Option<Result<Settings, UiError>> {
        let result = self.saving.as_ref()?.0.poll()?;
        let (_, cfg) = self.saving.take()?;
        Some(result.map(|()| {
            self.key.clear();
            *cfg
        }))
    }

    fn follow_address(&mut self, ctx: &Context, cfg: &AiSettings) {
        let base = provider::normalize(&cfg.base_url).ok();
        if base != self.base {
            // A key typed for one address must never reach another one.
            if self.base.is_some() || self.has_key() {
                self.key.clear();
                Self::forget(ctx);
            }
            self.models.clear();
            self.listing = None;
            self.test = None;
            self.result = None;
            self.stored = None;
            self.removal = None;
            self.lookup = base.clone().map(|base| {
                let vault = self.vault.clone();
                Job::start(
                    ctx,
                    // Typing an address changes it with every key. Look it up once it rests.
                    async move {
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        blocking(move || Ok(vault.get(&base)?.is_some())).await
                    },
                )
            });
            self.base = base;
        }
    }

    fn poll(&mut self, lang: crate::Language) {
        if let Some(result) = self.lookup.as_ref().and_then(Job::poll) {
            self.lookup = None;
            match result {
                Ok(found) => self.stored = Some(found),
                Err(e) => self.result = Some(Err(e.text(lang))),
            }
        }
        if let Some(result) = self.removal.as_ref().and_then(Job::poll) {
            self.removal = None;
            self.result = Some(match result {
                Ok(()) => {
                    self.stored = Some(false);
                    Ok(lang.pick("API key deleted", "已删除 API Key").into())
                }
                Err(e) => Err(e.text(lang)),
            });
        }
        if let Some(result) = self.listing.as_ref().and_then(Job::poll) {
            self.listing = None;
            self.result = Some(match result {
                Ok(models) => {
                    self.models = models;
                    Ok(crate::language::local_format!(
                        lang,
                        "Found {} models",
                        "已获取 {} 个模型",
                        self.models.len()
                    ))
                }
                Err(e) => Err(e.text(lang)),
            });
        }
        if let Some(result) = self.test.as_ref().and_then(Job::poll) {
            self.test = None;
            self.result = Some(match result {
                Ok(time) => Ok(crate::language::local_format!(
                    lang,
                    "Connected · {:.1} s",
                    "连接成功 · {:.1} 秒",
                    time.as_secs_f32()
                )),
                Err(e) => Err(e.text(lang)),
            });
        }
    }

    /// Start a request with the key in the field, or else the stored one.
    fn request<T: Send + 'static, F>(
        &mut self,
        ctx: &Context,
        cfg: &AiSettings,
        send: impl FnOnce(Box<dyn provider::Provider>) -> F + Send + 'static,
    ) -> Option<Job<T>>
    where
        F: Future<Output = Result<T, UiError>> + Send,
    {
        self.result = None;
        let endpoint = match cfg.endpoint() {
            Ok(endpoint) => endpoint,
            Err(e) => {
                self.result = Some(Err(e.text(crate::Language::current(ctx))));
                return None;
            }
        };
        let typed = Secret::new(&self.key);
        let vault = self.vault.clone();
        Some(Job::start(ctx, async move {
            let base = endpoint.base.clone();
            let key = match typed {
                Some(key) => Some(key),
                None => blocking(move || vault.get(&base)).await?,
            };
            send(connect(endpoint, key)?).await
        }))
    }

    pub(super) fn show(&mut self, s: &mut Sheet<'_>, settings: &mut Settings) -> bool {
        let cfg = &mut settings.ai;
        let l = s.lang;
        let ctx = s.ui.ctx().clone();
        self.follow_address(&ctx, cfg);
        self.poll(l);
        let left = if l == crate::Language::English {
            112.
        } else {
            96.
        };
        self.service(s, cfg, left);
        generation(s, cfg, left);
        prediction(s, cfg, left);
        integration(s, cfg);
        correction(s, cfg, left);
        shortcuts(s, settings, left)
    }

    fn service(&mut self, s: &mut Sheet<'_>, cfg: &mut AiSettings, left: f32) {
        let l = s.lang;
        let ctx = s.ui.ctx().clone();
        s.group_box(l.pick("Service", "服务"), 9., 332.);
        s.pref_check(
            40.,
            l.pick("&Enable the AI assistant", "启用 AI 助手"),
            &mut cfg.enabled,
        );
        s.caption(12., 81.5, l.pick("&Provider:", "服务商:"));
        let names: Vec<_> = Service::ALL.iter().map(|v| v.label(l)).collect();
        let current = Service::ALL.iter().position(|v| *v == cfg.service);
        if let Some(i) = s.combo(s.pref(left, 70.), &names, current.unwrap_or(0)) {
            cfg.service = Service::ALL[i];
            if cfg.service != Service::Custom {
                cfg.base_url = cfg.service.base_url().into();
                cfg.model.clear();
            }
        }
        s.caption(12., 111.5, l.pick("&Base URL:", "接口地址:"));
        s.edit(
            s.pref(left, 100.),
            &mut cfg.base_url,
            "https://api.example.com/v1",
            false,
        );
        s.caption(12., 141.5, l.pick("API &key:", "API Key:"));
        self.key_field(s, left, cfg);
        s.caption(12., 201.5, l.pick("&Model:", "模型:"));
        let row = s.pref(left, 190.);
        let split = row.right() - 72.;
        let field = row.with_max_x(split - 6.);
        let arrow = field.with_min_x(field.right() - 20.);
        s.edit(
            field.with_max_x(arrow.left()),
            &mut cfg.model,
            l.pick("Type or choose", "输入或选择模型"),
            false,
        );
        s.field_background(arrow);
        controls::outline(s.ui, arrow, s.p.line);
        s.arrow(arrow);
        let open = hit(s.ui, arrow, l.pick("Choose model", "选择模型"));
        let button = controls::button(
            s.ui,
            s.p,
            row.with_min_x(split),
            l.pick("&List", "获取列表"),
            false,
            self.listing.is_none(),
        );
        let refresh = button.clicked() && self.listing.is_none();
        if refresh || (open.clicked() && self.models.is_empty() && self.listing.is_none()) {
            self.listing =
                self.request(&ctx, cfg, |provider| async move { provider.models().await });
        }
        let mut popup = egui::Popup::menu(&open).anchor(field).width(row.width());
        if refresh {
            popup = popup.open_memory(egui::SetOpenCommand::Bool(true));
        }
        popup.show(|ui| {
            ui.set_width(row.width() - 14.);
            if self.listing.is_some() {
                ui.label(l.pick("Loading models...", "正在获取模型…"));
            } else if self.models.is_empty() {
                if let Some(Err(error)) = &self.result {
                    ui.label(error);
                } else {
                    ui.label(l.pick(
                        "No models found. Type a model name.",
                        "没有可用模型，请手动输入模型名。",
                    ));
                }
            } else {
                ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                    for name in &self.models {
                        let mut selected = *name == cfg.model;
                        if ui.checkbox(&mut selected, name).clicked() {
                            cfg.model.clone_from(name);
                            ui.close();
                        }
                    }
                });
            }
        });
        s.caption(12., 231.5, l.pick("&Timeout:", "请求超时:"));
        let suffix = l.pick(" s", " 秒");
        s.spin(s.pref(left, 220.), &mut cfg.timeout, 3..=300, suffix);
        let row = s.pref(12., 254.);
        let busy = self.test.is_some();
        let label = if busy {
            l.pick("Testing...", "正在测试…")
        } else {
            l.pick("Test &Connection", "测试连接")
        };
        let button = row.with_max_x(row.left() + 130.);
        if controls::button(s.ui, s.p, button, label, false, !busy).clicked() && !busy {
            let list = cfg.model.trim().is_empty();
            self.test = self.request(&ctx, cfg, move |provider| async move {
                let start = Instant::now();
                if list {
                    provider.models().await?;
                } else {
                    provider
                        .complete("Reply with the single word OK.", "ping")
                        .await?;
                }
                Ok(start.elapsed())
            });
        }
        let below = Rect::from_min_max(s.at(12., 282.), s.at(s.width() - 12., 328.));
        match &self.result {
            Some(Ok(message)) => {
                clipped(
                    s.ui,
                    row.with_min_x(button.right() + 8.),
                    message,
                    12.,
                    s.p.accent,
                );
                caption_in(s, below, privacy(l));
            }
            Some(Err(message)) => {
                let color = s.p.danger;
                wrapped(s, below, message, color);
            }
            None => caption_in(s, below, privacy(l)),
        }
    }

    fn key_field(&mut self, s: &mut Sheet<'_>, left: f32, cfg: &AiSettings) {
        let l = s.lang;
        let row = s.pref(left, 130.);
        let (delete, reveal) = (row.right() - 52., row.right() - 104.);
        let field = row.with_max_x(reveal - 6.);
        s.field_background(field);
        let hint = match self.stored {
            Some(true) => l.pick("Saved. Type to replace it", "已保存，输入新值可替换"),
            _ => l.pick("Not needed for local services", "本地服务可留空"),
        };
        let length = self.key.chars().count();
        let edit = super::super::field(&mut self.key, "")
            .hint_text(RichText::new(hint).color(if s.p.dark { s.p.line } else { s.p.muted }))
            .password(!self.reveal);
        let area = field.shrink2(vec2(5., 0.));
        let response = line_edit::show(s.ui, area, s.p.canvas, key_id(), length, edit);
        let line = if response.has_focus() {
            s.p.focus()
        } else {
            s.p.line
        };
        controls::outline(s.ui, field, line);
        let show = if self.reveal {
            l.pick("&Hide", "隐藏")
        } else {
            l.pick("&Show", "显示")
        };
        let button = row.with_min_x(reveal).with_max_x(delete - 4.);
        if controls::button(s.ui, s.p, button, show, false, true).clicked() {
            self.reveal = !self.reveal;
        }
        let stored = self.stored == Some(true) && self.removal.is_none();
        let button = row.with_min_x(delete);
        let remove = controls::button(s.ui, s.p, button, l.pick("&Delete", "删除"), false, stored);
        if stored
            && remove.clicked()
            && let Some(base) = self.base.clone()
        {
            let vault = self.vault.clone();
            self.removal = Some(Job::start(
                s.ui.ctx(),
                blocking(move || vault.delete(&base)),
            ));
        }
        let status = match (&self.base, self.stored) {
            (None, _) if !cfg.base_url.trim().is_empty() => l.pick(
                "Enter a complete http or https address",
                "请输入完整的 http 或 https 地址",
            ),
            (_, Some(true)) => l.pick(
                "Stored in the system credential manager",
                "密钥保存在系统凭据管理器中",
            ),
            (_, Some(false)) => l.pick("No key for this address", "此地址没有保存的密钥"),
            _ => "",
        };
        clipped(s.ui, s.pref(left, 158.), status, 12., s.p.muted);
    }
}

fn privacy(l: crate::Language) -> &'static str {
    l.pick(
        "Requests go straight from this computer to the address above.",
        "请求由本机直接发往上方地址，不经过中转服务。",
    )
}

pub(super) fn wrapped(s: &Sheet<'_>, r: Rect, text: &str, color: egui::Color32) {
    let galley = s.ui.painter().layout(
        text.into(),
        egui::FontId::proportional(12.),
        color,
        r.width(),
    );
    s.ui.painter_at(r).galley(r.min, galley, color);
}

fn caption_in(s: &Sheet<'_>, r: Rect, text: &str) {
    wrapped(s, r, text, s.p.muted);
}

fn generation(s: &mut Sheet<'_>, cfg: &mut AiSettings, left: f32) {
    let l = s.lang;
    s.group_box(l.pick("Commands From Text", "自然语言生成命令"), 338., 530.);
    s.pref_check(
        369.,
        l.pick("&Generate commands from text", "启用自然语言生成命令"),
        &mut cfg.generation,
    );
    s.pref_check(
        395.,
        l.pick("Confirm &risky commands twice", "执行高风险命令前二次确认"),
        &mut cfg.confirm_risky,
    );
    s.pref_check(
        421.,
        l.pick("Share terminal &context", "允许使用终端上下文"),
        &mut cfg.share_context,
    );
    let r = Rect::from_min_max(s.at(42., 446.), s.at(s.width() - 12., 494.));
    caption_in(
        s,
        r,
        l.pick(
            "Sends the directory, current input, recent commands and exit status with requests. Output is only sent when you attach it.",
            "请求将附带工作目录、当前输入、最近命令和退出状态。终端输出仅在你勾选附带时发送。",
        ),
    );
    s.caption(12., 509.5, l.pick("Input pre&fix:", "输入前缀:"));
    s.edit(
        s.pref(left, 498.),
        &mut cfg.prefix,
        l.pick("Empty turns it off", "留空则关闭"),
        false,
    );
}

fn prediction(s: &mut Sheet<'_>, cfg: &mut AiSettings, left: f32) {
    let l = s.lang;
    s.group_box(l.pick("Inline Suggestions", "行内预测"), 536., 920.);
    s.pref_check(
        567.,
        l.pick("Suggest from command &history", "根据历史命令预测"),
        &mut cfg.history_prediction,
    );
    s.pref_check(
        593.,
        l.pick(
            "Include the shell's history file",
            "包含本机 Shell 历史文件",
        ),
        &mut cfg.shell_history,
    );
    s.pref_check(
        619.,
        l.pick(
            "Suggest with a model on this computer",
            "使用本机模型实时预测",
        ),
        &mut cfg.local_prediction,
    );
    s.caption(12., 660.5, l.pick("Local URL:", "本机地址:"));
    s.edit(
        s.pref(left, 649.),
        &mut cfg.local_url,
        Service::Ollama.base_url(),
        false,
    );
    s.caption(12., 690.5, l.pick("Local model:", "本机模型:"));
    s.edit(s.pref(left, 679.), &mut cfg.local_model, "", false);
    s.pref_check(
        709.,
        l.pick("Suggest with the service above", "使用上方服务实时预测"),
        &mut cfg.cloud_prediction,
    );
    let r = Rect::from_min_max(s.at(42., 734.), s.at(s.width() - 12., 796.));
    caption_in(
        s,
        r,
        l.pick(
            "Uploads the line you are typing after each pause, when no history entry matches. Lines that look like credentials are skipped. Off by default.",
            "没有匹配的历史命令时，每次停顿都会上传正在输入的命令行。疑似含凭据的内容会跳过。默认关闭。",
        ),
    );
    s.caption(12., 811.5, l.pick("&Delay:", "预测延迟:"));
    s.spin(
        s.pref(left, 800.),
        &mut cfg.delay,
        100..=5000,
        l.pick(" ms", " 毫秒"),
    );
    s.pref_check(
        832.,
        l.pick("Suggest code in the file editor", "编辑远程文件时预测代码"),
        &mut cfg.editor_prediction,
    );
    let r = Rect::from_min_max(s.at(42., 857.), s.at(s.width() - 12., 919.));
    caption_in(
        s,
        r,
        l.pick(
            "Sends the file name and the code around the cursor to the service above after each pause. Lines that look like credentials are hidden. Off by default.",
            "每次停顿后，向上方服务发送文件名和光标附近的代码。疑似凭据的行会隐去。默认关闭。",
        ),
    );
}

fn shortcuts(s: &mut Sheet<'_>, cfg: &Settings, left: f32) -> bool {
    use crate::ui::shortcuts::Prediction;
    let l = s.lang;
    s.group_box(l.pick("Shortcuts", "快捷键"), 926., 1048.);
    for (y, name, command) in [
        (961., l.pick("Ask AI:", "打开输入框:"), Command::Assistant),
        (
            983.,
            l.pick("Next:", "下一条预测:"),
            Command::Prediction(Prediction::Next),
        ),
        (
            1005.,
            l.pick("Previous:", "上一条预测:"),
            Command::Prediction(Prediction::Previous),
        ),
    ] {
        s.caption(12., y, name);
        let label = cfg
            .binding(command)
            .map(shortcuts::Chord::label)
            .unwrap_or_else(|| l.pick("Unbound", "未绑定").into());
        s.caption(left, y, &label);
    }
    controls::button(
        s.ui,
        s.p,
        s.pref(12., 1017.),
        l.pick("Manage Shortcuts", "管理快捷键"),
        false,
        true,
    )
    .clicked()
}

fn integration(s: &mut Sheet<'_>, cfg: &mut AiSettings) {
    let l = s.lang;
    s.pref_check(
        1056.,
        l.pick(
            "Load shell integration in new local tabs",
            "新建本地终端时加载 Shell 集成",
        ),
        &mut cfg.shell_integration,
    );
    let row = s.pref(12., 1086.);
    let half = (row.width() / 2.).round();
    for (r, shell) in [
        (row.with_max_x(row.left() + half - 3.), "zsh"),
        (row.with_min_x(row.left() + half + 3.), "bash"),
    ] {
        let name =
            crate::language::local_format!(l, "Copy {shell} script", "复制 {shell} 远程脚本");
        let button = controls::button(s.ui, s.p, r, &name, false, true).on_hover_text(l.pick(
            "Paste it into a remote host's shell profile to report prompts over SSH.",
            "粘贴到远程主机的 Shell 配置中，即可通过 SSH 识别命令行。",
        ));
        if button.clicked() {
            s.ui.ctx()
                .copy_text(crate::session::integration::script(shell).into());
        }
    }
}

fn correction(s: &mut Sheet<'_>, cfg: &mut AiSettings, left: f32) {
    let l = s.lang;
    s.group_box(l.pick("Command Correction", "实时命令纠错"), 1122., 1485.);
    s.pref_check(
        1153.,
        l.pick("Check command spelling locally", "本地检查命令拼写"),
        &mut cfg.spell_check,
    );
    s.pref_check(
        1179.,
        l.pick("Underline possible errors", "用波浪线标记疑似错误"),
        &mut cfg.underline_errors,
    );
    s.pref_check(
        1205.,
        l.pick("Use Tab to fix spelling", "用 Tab 修复拼写错误"),
        &mut cfg.correction_tab,
    );
    s.pref_check(
        1231.,
        l.pick("Check subcommands", "检查子命令"),
        &mut cfg.check_subcommands,
    );
    s.pref_check(
        1257.,
        l.pick("Check common options", "检查常用参数"),
        &mut cfg.check_options,
    );
    s.caption(12., 1298.5, l.pick("Check delay:", "检测延迟:"));
    s.spin(
        s.pref(left, 1287.),
        &mut cfg.correction_delay,
        100..=5000,
        l.pick(" ms", " 毫秒"),
    );
    s.caption(12., 1328.5, l.pick("Sensitivity:", "灵敏度:"));
    let levels = [
        l.pick("Low", "低"),
        l.pick("Standard", "标准"),
        l.pick("High", "高"),
    ];
    if let Some(i) = s.combo(
        s.pref(left, 1317.),
        &levels,
        cfg.correction_sensitivity.into(),
    ) {
        cfg.correction_sensitivity = i as u8;
    }
    s.caption(12., 1358.5, l.pick("Ignore:", "忽略词典:"));
    s.edit(
        s.pref(left, 1347.),
        &mut cfg.ignored_commands,
        l.pick("Separate names with commas", "用逗号分隔命令名"),
        false,
    );
    s.pref_check(
        1377.,
        l.pick(
            "Review commands with the service above",
            "使用上方服务进行 AI 语义纠错",
        ),
        &mut cfg.semantic_check,
    );
    let area = Rect::from_min_max(s.at(42., 1403.), s.at(s.width() - 12., 1480.));
    caption_in(s, area, l.pick(
        "Sends the current line to the model after a pause, even when prediction is off. Skips likely secrets. Review the changes before replacing the line.",
        "开启后，输入停顿时会向模型发送当前命令行，即使已关闭实时预测。跳过疑似凭据。预览并确认后才会替换，不会执行。",
    ));
}
