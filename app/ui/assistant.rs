//! The panel that turns a request into commands for one terminal session.
use super::*;
use crate::{
    AiSettings,
    ai::{
        Job, Shortcut, blocking,
        context::{self, Environment, Shared, Step},
        credentials,
        provider::connect,
        safety::{self, Risk},
    },
    monitor::Host,
    session::Console,
};
use egui::{Area, Frame, Id, Margin, RichText, TextEdit, Ui, pos2, vec2};
use egui_phosphor::regular as ico;
use std::collections::BTreeMap;

/// Rows of output in a request that the user attached the terminal to.
const OUTPUT_ROWS: i32 = 40;
/// A second Enter this soon is the first one held down or pressed twice by accident.
const CONFIRM_DELAY: Duration = Duration::from_millis(600);

pub(super) struct Assistant {
    pub vault: credentials::Shared,
    panel: Option<Panel>,
    hosts: BTreeMap<u64, Host>,
}

impl Default for Assistant {
    fn default() -> Self {
        Self {
            vault: std::sync::Arc::new(credentials::Memory::default()),
            panel: None,
            hosts: BTreeMap::new(),
        }
    }
}

struct Panel {
    /// The only session that this panel may write to.
    pane: u64,
    serial: u64,
    request: String,
    command: String,
    attach: bool,
    stage: Stage,
    notice: String,
    composing: bool,
    action: Option<Action>,
    anchor: egui::Rect,
}

enum Stage {
    Ask,
    Loading(Job<Answer>),
    Failed(String),
    Ready(Plan),
}

struct Answer {
    host: Option<Host>,
    steps: Vec<Step>,
}

struct Plan {
    steps: Vec<Step>,
    index: usize,
    since: Instant,
    /// Set by a first key that needs another one, for exactly this command. `true` runs it.
    armed: Option<(Instant, String, bool)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    /// Enter in the request: generate. Enter in the command: run.
    Submit,
    Run,
    Insert,
    Copy,
    Generate,
    Stop,
    Settings,
    EditRequest,
    EditCommand,
    Close,
}

/// What is known about a target, and what must not leave this computer.
pub(super) struct Facts {
    host: Option<Host>,
    socket: Option<PathBuf>,
    remote: bool,
    private: Vec<(String, &'static str)>,
}

impl Facts {
    /// `probe` allows one lookup over the open SSH connection.
    pub async fn resolve(
        mut self,
        shared: Option<Shared>,
        probe: bool,
    ) -> (Environment, Option<Host>) {
        if self.host.is_none()
            && probe
            && let Some(socket) = self.socket
        {
            self.host = blocking(move || Ok(crate::monitor::identify(&socket)))
                .await
                .unwrap_or_default();
        }
        if let Some(host) = &self.host
            && self.remote
        {
            self.private.push((host.name.clone(), "HOST"));
        }
        let known = self.host.clone().unwrap_or_default();
        let name = |text: String| {
            if text.is_empty() {
                "unknown".into()
            } else {
                text
            }
        };
        let environment = Environment {
            operating_system: name(known.system),
            shell: name(known.shell),
            session: if self.remote { "ssh" } else { "local" },
            shared: shared.map(|s| s.redact(self.private)),
        };
        (environment, self.host.filter(|_| self.remote))
    }
}

fn request_id() -> Id {
    Id::new("assistant-request")
}

fn command_id() -> Id {
    Id::new("assistant-command")
}

fn focus(ctx: &Context, editor: Id) {
    // TerminalApp::editing routes input by this state, before the first paint.
    if TextEdit::load_state(ctx, editor).is_none() {
        egui::text_edit::TextEditState::default().store(ctx, editor);
    }
    ctx.memory_mut(|m| m.request_focus(editor));
}

fn release(ctx: &Context) {
    for editor in [request_id(), command_id()] {
        ctx.memory_mut(|m| m.surrender_focus(editor));
        // The undo history would outlive the panel.
        ctx.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(editor));
    }
}

impl Assistant {
    /// Take the panel's keys before a text field sees them. Only the last key of
    /// a batch counts, and none of them while an input method is composing.
    pub fn capture(&mut self, ctx: &Context, cfg: &AiSettings, raw: &mut egui::RawInput) {
        let Some(panel) = &mut self.panel else {
            return;
        };
        let focused = ctx.memory(|m| m.focused());
        let in_command = focused == Some(command_id());
        if !in_command && focused != Some(request_id()) {
            return;
        }
        let mut ime = panel.composing;
        for event in &raw.events {
            match event {
                Event::Ime(ImeEvent::Preedit(text)) => {
                    panel.composing = !text.is_empty();
                    ime |= panel.composing;
                }
                Event::Ime(ImeEvent::Commit(_) | ImeEvent::Disabled) => {
                    panel.composing = false;
                    ime = true;
                }
                _ => (),
            }
        }
        let open = Shortcut::parse(&cfg.open_key);
        let ready = matches!(panel.stage, Stage::Ready(_));
        let mut action = None;
        raw.events.retain(|event| {
            let (key, modifiers, repeat) = match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat,
                    ..
                } => (*key, *modifiers, *repeat),
                Event::Text(_) | Event::Paste(_) | Event::Ime(_) | Event::Cut => {
                    action = action.filter(|a| *a == Action::Close);
                    return true;
                }
                _ => return true,
            };
            let pressed = if open.is_some_and(|s| s.matches(key, modifiers)) {
                Action::Close
            } else {
                match key {
                    Key::Escape => Action::Close,
                    Key::Enter if in_command => Action::Run,
                    Key::Enter => Action::Submit,
                    Key::Tab => Action::Insert,
                    Key::ArrowUp if ready && modifiers.is_none() => Action::EditRequest,
                    Key::ArrowDown if ready && modifiers.is_none() => Action::EditCommand,
                    _ => {
                        action = action.filter(|a| *a == Action::Close);
                        return true;
                    }
                }
            };
            let plain = modifiers.is_none() || pressed == Action::Close;
            if action != Some(Action::Close) {
                action = (plain && !ime && !repeat).then_some(pressed);
            }
            false
        });
        panel.action = action;
    }
}

impl TerminalApp {
    /// What requests may say about a pane. Names stay here and are only used to redact.
    pub(super) fn facts(&self, id: u64) -> Facts {
        let pane = &self.desk.panes[&id];
        let session = pane.session.as_ref().ok();
        let mut private = Vec::new();
        let (host, remote) = match &pane.target {
            Target::Local(shell, ..) => {
                if let Some(home) = dirs::home_dir() {
                    private.push((home.to_string_lossy().into_owned(), "~"));
                }
                if let Ok(user) = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }) {
                    private.push((user, "USER"));
                }
                #[cfg(unix)]
                let name = rustix::system::uname()
                    .nodename()
                    .to_string_lossy()
                    .into_owned();
                #[cfg(windows)]
                let name = std::env::var("COMPUTERNAME").unwrap_or_default();
                if let Some((short, _)) = name.split_once('.') {
                    private.push((short.into(), "HOST"));
                }
                private.push((name, "HOST"));
                let system = match std::env::consts::OS {
                    "macos" => "macOS",
                    "linux" => "Linux",
                    "windows" => "Windows",
                    other => other,
                };
                let host = Host {
                    system: system.into(),
                    shell: shell.label(),
                    name: String::new(),
                };
                (Some(host), false)
            }
            Target::Remote(_, server) => {
                private.push((server.host.clone(), "HOST"));
                private.push((server.user.clone(), "USER"));
                if let Some(sample) = session
                    .and_then(|s| s.monitor.as_ref())
                    .and_then(|m| m.sample.as_ref())
                {
                    private.push((sample.ip.clone(), "HOST"));
                }
                let known = session.and_then(|s| self.assistant.hosts.get(&s.serial));
                (known.cloned(), true)
            }
        };
        Facts {
            host,
            socket: session
                .and_then(|s| s.monitor.as_ref())
                .and_then(|m| m.socket()),
            remote,
            private,
        }
    }

    pub(super) fn assistant_key(
        &mut self,
        ctx: &Context,
        key: Key,
        modifiers: egui::Modifiers,
    ) -> bool {
        let cfg = &self.cfg.ai;
        let open = cfg.enabled
            && cfg.generation
            && Shortcut::parse(&cfg.open_key).is_some_and(|s| s.matches(key, modifiers));
        if open {
            self.open_assistant(ctx);
        }
        open
    }

    /// Whether `text` starts a request on an empty command line. An input method
    /// may commit the prefix together with the first words.
    pub(super) fn assistant_prefix(&mut self, ctx: &Context, text: &str) -> bool {
        let cfg = &self.cfg.ai;
        if !cfg.enabled || !cfg.generation || !cfg.configured() || cfg.prefix.is_empty() {
            return false;
        }
        let Some(request) = text.strip_prefix(&cfg.prefix).map(str::to_owned) else {
            return false;
        };
        if !self.settled_line().is_some_and(|line| line.text.is_empty()) {
            return false;
        }
        self.open_assistant(ctx);
        if let Some(panel) = &mut self.assistant.panel
            && !request.is_empty()
        {
            panel.request = request;
            panel.stage = Stage::Ask;
            focus(ctx, request_id());
        }
        true
    }

    pub(super) fn open_assistant(&mut self, ctx: &Context) {
        let lang = self.cfg.language;
        if !self.cfg.ai.enabled || !self.cfg.ai.generation {
            return self.notify(lang.pick(
                "Turn on command generation in Preferences first",
                "请先在偏好设置中启用命令生成",
            ));
        }
        let target = self
            .desk
            .active_id()
            .filter(|_| self.terminal_visible())
            .map(|id| (id, &self.desk.panes[&id]))
            .filter(|(_, p)| p.live() && !matches!(p.target, Target::Remote(Protocol::Sftp, _)));
        let Some((pane, Ok(session))) = target.map(|(id, p)| (id, &p.session)) else {
            return self.notify(lang.pick(
                "Select a running shell session first",
                "请先选择运行中的 Shell 会话",
            ));
        };
        let (serial, anchor) = (session.serial, session.caret);
        self.find = None;
        if let Some(panel) = &self.assistant.panel
            && panel.serial == serial
        {
            let ready = matches!(panel.stage, Stage::Ready(_));
            focus(ctx, if ready { command_id() } else { request_id() });
        } else {
            release(ctx);
            self.assistant.panel = Some(Panel {
                pane,
                serial,
                request: String::new(),
                command: String::new(),
                attach: false,
                stage: Stage::Ask,
                notice: String::new(),
                composing: false,
                action: None,
                anchor,
            });
            focus(ctx, request_id());
        }
        ctx.request_repaint();
    }

    pub(super) fn show_assistant(&mut self, ctx: &Context, p: Palette) {
        let area = Id::new("assistant");
        let Some(mut panel) = self.assistant.panel.take() else {
            // egui disables an area while measuring it for the first time, which would
            // take the focus and the first characters. Measure it before it is needed.
            if egui::AreaState::load(ctx, area).is_none() {
                Area::new(area).order(egui::Order::Middle).show(ctx, |_| ());
            }
            return;
        };
        let lang = self.cfg.language;
        let session = self
            .active()
            .filter(|s| s.serial == panel.serial && !s.exited())
            .filter(|_| self.desk.active_id() == Some(panel.pane) && self.terminal_visible())
            .filter(|_| self.cfg.ai.enabled && self.cfg.ai.generation);
        let Some(session) = session else {
            // Dropping the panel cancels its request, so no answer can arrive later.
            release(ctx);
            return;
        };
        if session.caret.is_positive() {
            panel.anchor = session.caret;
        }
        if let Stage::Loading(job) = &panel.stage
            && let Some(result) = job.poll()
        {
            panel.stage = match result {
                Ok(answer) => {
                    if let Some(host) = answer.host {
                        self.assistant.hosts.insert(panel.serial, host);
                    }
                    panel.command.clone_from(&answer.steps[0].command);
                    if ctx.memory(|m| m.has_focus(request_id())) {
                        focus(ctx, command_id());
                    }
                    Stage::Ready(Plan {
                        steps: answer.steps,
                        index: 0,
                        since: Instant::now(),
                        armed: None,
                    })
                }
                Err(e) => Stage::Failed(e.text(lang)),
            };
        }
        let action = panel.action.take();
        let clicked = self.paint_assistant(ctx, p, &mut panel);
        if clicked.is_some() && !ctx.memory(|m| m.has_focus(request_id())) {
            // Keep the keyboard in the panel after a click on one of its buttons.
            let ready = matches!(panel.stage, Stage::Ready(_));
            focus(ctx, if ready { command_id() } else { request_id() });
        }
        let keep = match clicked.or(action) {
            None => true,
            Some(Action::Close) => false,
            Some(Action::Submit | Action::Generate) => {
                self.generate(ctx, &mut panel);
                true
            }
            Some(Action::Stop) => {
                panel.stage = Stage::Ask;
                true
            }
            Some(Action::Settings) => {
                self.run(ctx, Command::Settings);
                if let Some(Dialog::Preferences { page, .. }) = &mut self.dialog {
                    *page = dialogs::Page::Assistant;
                }
                true
            }
            Some(Action::EditRequest) => {
                focus(ctx, request_id());
                true
            }
            Some(Action::EditCommand) => {
                focus(ctx, command_id());
                true
            }
            Some(Action::Copy) => {
                if matches!(panel.stage, Stage::Ready(_)) {
                    ctx.copy_text(panel.command.clone());
                    panel.notice = lang.pick("Command copied", "已复制命令").into();
                }
                true
            }
            Some(action @ (Action::Run | Action::Insert)) => {
                self.deliver(ctx, &mut panel, action == Action::Run)
            }
        };
        if keep {
            self.assistant.panel = Some(panel);
        } else {
            release(ctx);
            ctx.request_repaint();
        }
    }

    fn generate(&mut self, ctx: &Context, panel: &mut Panel) {
        let lang = self.cfg.language;
        let request = panel.request.trim().to_owned();
        if request.is_empty() || matches!(panel.stage, Stage::Loading(_)) {
            return;
        }
        panel.notice.clear();
        focus(ctx, request_id());
        if !self.cfg.ai.configured() {
            panel.stage = Stage::Failed(
                lang.pick(
                    "Choose a service and a model in Preferences first",
                    "请先在偏好设置中选择服务和模型",
                )
                .into(),
            );
            return;
        }
        let endpoint = match self.cfg.ai.endpoint() {
            Ok(endpoint) => endpoint,
            Err(e) => {
                panel.stage = Stage::Failed(e.text(lang));
                return;
            }
        };
        let Some(session) = self.active() else {
            return;
        };
        let mut shared = Shared::default();
        if self.cfg.ai.share_context {
            // Lines behind a guessed prompt may belong to another program.
            let confirmed = match session.console() {
                Console::Line(input) if input.confirmed => Some(input.text),
                _ => None,
            };
            let recent = self.suggestions.recent(session.serial);
            shared = Shared {
                directory: session.directory(),
                recent_commands: recent
                    .take(if confirmed.is_some() { 10 } else { 0 })
                    .cloned()
                    .collect(),
                current_input: confirmed.unwrap_or_default(),
                last_exit_status: session.last_exit(),
                ..shared
            };
        }
        if panel.attach {
            shared.terminal_output = session.recent_output(OUTPUT_ROWS);
        }
        let shared = (self.cfg.ai.share_context || panel.attach).then_some(shared);
        let facts = self.facts(panel.pane);
        let vault = self.assistant.vault.clone();
        panel.stage = Stage::Loading(Job::start(ctx, async move {
            let base = endpoint.base.clone();
            let key = blocking(move || vault.get(&base)).await?;
            let provider = connect(endpoint, key)?;
            let (environment, host) = facts.resolve(shared, true).await;
            let steps = context::generate(provider, lang, environment, request).await?;
            Ok(Answer { host, steps })
        }));
    }

    /// Send the reviewed command. Returns whether the panel stays open.
    fn deliver(&mut self, ctx: &Context, panel: &mut Panel, run: bool) -> bool {
        let lang = self.cfg.language;
        let Stage::Ready(plan) = &mut panel.stage else {
            return true;
        };
        // The user may have edited or pasted into the command.
        let command = match safety::clean(&panel.command) {
            Ok(command) => command,
            Err(e) => {
                panel.notice = e.text(lang);
                return true;
            }
        };
        let Some(pane) = self.desk.panes.get(&panel.pane) else {
            return false;
        };
        let Ok(session) = &pane.session else {
            return false;
        };
        if run && plan.since.elapsed() < CONFIRM_DELAY {
            // Meant for the request: nobody has read the command yet.
            return true;
        }
        let console = session.console();
        let refused = match &console {
            Console::Busy => Some(lang.pick(
                "A program is still running in this terminal. Wait for the prompt",
                "终端中的程序仍在运行，请等待命令提示符",
            )),
            Console::Line(input) if input.text.is_empty() => None,
            // No key clears the line in every editing mode, so leave that to the user.
            Console::Line(_) | Console::Editing => Some(lang.pick(
                "Clear the text on the command line first",
                "请先清空命令行中已有的内容",
            )),
            Console::Unknown => None,
        };
        if let Some(reason) = refused {
            panel.notice = reason.into();
            return true;
        }
        let guessed = !matches!(&console, Console::Line(input) if input.confirmed);
        // Text to the right may be a right-hand prompt, or part of a command.
        let unclear = !matches!(&console, Console::Line(input) if input.at_end);
        let risky = self.cfg.ai.confirm_risky && !safety::risks(&command).is_empty();
        if (run && (risky || guessed)) || unclear {
            let same = |armed: &&(Instant, String, bool)| armed.1 == command && armed.2 == run;
            let armed = plan.armed.as_ref().filter(same);
            if armed.is_none_or(|(since, ..)| since.elapsed() < CONFIRM_DELAY) {
                if armed.is_none() {
                    plan.armed = Some((Instant::now(), command, run));
                }
                panel.notice = match (guessed, run) {
                    (true, true) => lang.pick(
                        "Cannot tell whether a shell is waiting for input. Check the terminal, then press Enter again to run",
                        "无法确认终端正在等待命令。请核对终端后再次按回车执行",
                    ),
                    (true, false) => lang.pick(
                        "Cannot tell whether a shell is waiting for input. Check the terminal, then press Tab again to insert",
                        "无法确认终端正在等待命令。请核对终端后再次按 Tab 插入",
                    ),
                    _ => lang.pick(
                        "Check the command, then press Enter again to run it",
                        "请核对命令，再次按回车确认执行",
                    ),
                }
                .into();
                return true;
            }
        }
        if run {
            if !session.send_command(&command) {
                panel.notice = lang.pick("Session disconnected", "会话已断开").into();
                return true;
            }
            if !self.cfg.private_commands {
                self.suggestions
                    .record(panel.serial, &pane.target, &command);
            }
        } else {
            session.paste(&command);
        }
        self.blink_start = Instant::now();
        release(ctx);
        ctx.request_repaint();
        plan.armed = None;
        plan.index += 1;
        let Some(step) = plan.steps.get(plan.index) else {
            return false;
        };
        // Output may ask for a password next, so the terminal keeps the keyboard.
        panel.command.clone_from(&step.command);
        panel.notice = crate::language::local_format!(
            lang,
            "Check the result, then press {} for the next step",
            "请核对结果，按 {} 继续下一步",
            self.cfg.ai.open_key
        );
        true
    }

    fn paint_assistant(&self, ctx: &Context, p: Palette, panel: &mut Panel) -> Option<Action> {
        let lang = self.cfg.language;
        let enabled = self.dialog.is_none();
        let screen = ctx.content_rect().shrink(6.);
        let width = screen.width().min(560.);
        // Leave the current line visible, above it when the space below is short.
        let below = screen.bottom() - panel.anchor.bottom() > 210.;
        let anchor = if !panel.anchor.is_positive() {
            pos2(screen.center().x - width / 2., screen.top() + 80.)
        } else if below {
            panel.anchor.left_bottom() + vec2(0., 6.)
        } else {
            panel.anchor.left_top() - vec2(0., 6.)
        };
        let mut action = None;
        Area::new(Id::new("assistant"))
            .order(egui::Order::Middle)
            .pivot(if below || !panel.anchor.is_positive() {
                egui::Align2::LEFT_TOP
            } else {
                egui::Align2::LEFT_BOTTOM
            })
            .fixed_pos(anchor)
            .constrain_to(screen)
            .enabled(enabled)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(p.raised)
                    .stroke(egui::Stroke::new(
                        1_f32,
                        p.line.lerp_to_gamma(p.accent, 0.5),
                    ))
                    .corner_radius(6)
                    .inner_margin(Margin::same(9))
                    .shadow(ctx.style().visuals.popup_shadow)
                    .show(ui, |ui| {
                        ui.set_width(width - 20.);
                        ui.spacing_mut().item_spacing = vec2(6., 6.);
                        action = self.assistant_body(ui, p, lang, panel);
                    });
            });
        action
    }

    fn assistant_body(
        &self,
        ui: &mut Ui,
        p: Palette,
        lang: crate::Language,
        panel: &mut Panel,
    ) -> Option<Action> {
        let mut action = None;
        let mut act = |clicked: bool, what| {
            if clicked {
                action = Some(what);
            }
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(ico::SPARKLE).size(15.).color(p.accent));
            let width = ui.available_width() - 26.;
            editor(ui, p, width, |ui| {
                TextEdit::singleline(&mut panel.request)
                    .font(egui::FontId::monospace(12.))
                    .id(request_id())
                    .hint_text(lang.pick(
                        "Describe what to do, Enter to generate",
                        "描述要执行的操作，回车生成命令",
                    ))
                    .char_limit(2000)
                    .frame(false)
                    .margin(0)
                    .desired_width(f32::INFINITY)
                    .show(ui)
                    .response
            });
            act(
                ui.add(egui::Button::new(RichText::new(ico::X).color(p.muted)).frame(false))
                    .on_hover_text(lang.pick("Cancel    Esc", "取消    Esc"))
                    .clicked(),
                Action::Close,
            );
        });
        match &mut panel.stage {
            Stage::Ask => {
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut panel.attach,
                        RichText::new(lang.pick(
                            "Attach recent terminal output",
                            "附带最近的终端输出",
                        ))
                        .size(12.),
                    )
                    .on_hover_text(lang.pick(
                        "Sends up to 40 visible lines with this request. Lines that look like credentials, and known host and user names, are removed first.",
                        "随本次请求发送最多 40 行输出。疑似凭据的行以及已知的主机名和用户名会先被移除。",
                    ));
                    if !self.cfg.ai.configured() {
                        act(
                            ui.button(lang.pick("Set up a service...", "配置服务…"))
                                .clicked(),
                            Action::Settings,
                        );
                    }
                });
            }
            Stage::Loading(_) => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(14.));
                    note(ui, p.muted, lang.pick("Generating...", "正在生成…"));
                    act(ui.button(lang.pick("Stop", "停止")).clicked(), Action::Stop);
                });
            }
            Stage::Failed(message) => {
                note(ui, p.danger, message);
                ui.horizontal(|ui| {
                    act(
                        ui.button(lang.pick("Retry", "重试")).clicked(),
                        Action::Generate,
                    );
                    act(
                        ui.button(lang.pick("Preferences...", "偏好设置…"))
                            .clicked(),
                        Action::Settings,
                    );
                });
            }
            Stage::Ready(plan) => {
                let step = &plan.steps[plan.index];
                if plan.steps.len() > 1 {
                    let (n, count) = (plan.index + 1, plan.steps.len());
                    note(
                        ui,
                        p.muted,
                        &crate::language::local_format!(
                            lang,
                            "Step {n} of {count}. Each step needs your confirmation",
                            "第 {n} 步，共 {count} 步，每一步都需要确认"
                        ),
                    );
                }
                let width = ui.available_width();
                editor(ui, p, width, |ui| {
                    TextEdit::multiline(&mut panel.command)
                        .id(command_id())
                        .font(egui::FontId::monospace(13.))
                        .desired_rows(1)
                        .return_key(None)
                        .frame(false)
                        .margin(0)
                        .desired_width(f32::INFINITY)
                        .show(ui)
                        .response
                });
                let edited = panel.command.trim() != step.command;
                if !step.explanation.is_empty() && !edited {
                    note(ui, p.text, &step.explanation);
                }
                let risks = safety::risks(&panel.command);
                if !risks.is_empty() {
                    let names: Vec<_> = risks.iter().map(|r: &Risk| r.label(lang)).collect();
                    let names = names.join(lang.pick(", ", "、"));
                    note(
                        ui,
                        p.danger,
                        &crate::language::local_format!(
                            lang,
                            "{} Risky: {names}",
                            "{} 高风险：{names}",
                            ico::WARNING
                        ),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for (label, what) in [
                        (lang.pick("Insert  Tab", "插入  Tab"), Action::Insert),
                        (lang.pick("Run  Enter", "执行  回车"), Action::Run),
                        (lang.pick("Copy", "复制"), Action::Copy),
                        (lang.pick("Regenerate", "重新生成"), Action::Generate),
                    ] {
                        act(ui.button(label).clicked(), what);
                    }
                });
            }
        }
        if !panel.notice.is_empty() {
            note(ui, p.amber, &panel.notice);
        }
        action
    }
}

fn note(ui: &mut Ui, color: egui::Color32, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(12.).color(color)).wrap());
}

fn editor(ui: &mut Ui, p: Palette, width: f32, add: impl FnOnce(&mut Ui) -> egui::Response) {
    let frame = Frame::NONE
        .fill(p.field)
        .corner_radius(3)
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(width - 12.);
            add(ui)
        });
    ui.painter().rect_stroke(
        frame.response.rect,
        3.,
        egui::Stroke::new(
            1_f32,
            if frame.inner.has_focus() {
                p.accent
            } else {
                p.line
            },
        ),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
impl Assistant {
    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }
}
