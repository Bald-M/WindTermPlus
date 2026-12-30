mod assistant;
mod chrome;
mod command;
mod command_bar;
#[cfg(target_os = "macos")]
mod core_text;
mod correction;
mod dialogs;
mod docks;
mod files;
mod focus;
mod icons;
mod line_edit;
mod mcp;
#[cfg(target_os = "macos")]
mod menu;
mod panes;
mod popup;
mod resources;
mod screen;
mod sender;
mod shortcuts;
mod suggestion;
mod theme;
mod widgets;

use crate::{
    connection::{Protocol, Server, Shell, Target},
    input,
    layout::{Axis, Node},
    session::Session,
    settings::Settings,
    transfer::{Direction, Transfer},
    workspace::{Group, Pane, Workspace, local},
};
use alacritty_terminal::{grid::Scroll, term::TermMode};
use command::{Command, Others};
use eframe::egui::{self, Context, Event, ImeEvent, Key, ViewportCommand};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use theme::Palette;

enum SessionEdit {
    New,
    Saved(usize),
    Defaults { parent: Option<Box<Dialog>> },
}

enum Dialog {
    Highlights {
        serial: u64,
        texts: [String; 7],
    },
    Server {
        mode: SessionEdit,
        draft: Server,
        form: Box<dialogs::ConnectionForm>,
        error: String,
        focus: bool,
    },
    Preferences {
        draft: Box<Settings>,
        page: dialogs::Page,
        window: dialogs::PanelSize,
        error: String,
        assistant: Box<dialogs::AssistantForm>,
        keyboard: Box<dialogs::Keyboard>,
    },
    Rename {
        id: u64,
        name: String,
        focus: bool,
    },
    Paste {
        id: u64,
        text: String,
        delivery: Option<sender::Options>,
    },
    Mcp(mcp::Pending),
    Execute {
        id: u64,
        text: String,
    },
    Transfer {
        id: u64,
        draft: Transfer,
        error: String,
    },
    Filer(Box<files::Form>),
    Login(Box<dialogs::LoginForm>),
    Document(Box<files::Document>),
    Delete(usize),
    ConfirmClose(u64, bool),
    Quit {
        silence: bool,
        /// What was open before. It returns if the user stays.
        parent: Option<Box<Dialog>>,
    },
    CloseTabs(Vec<u64>),
    Disconnect(u64),
    Focus(focus::Profile),
    Error(String),
}

#[derive(Default)]
struct Search {
    query: String,
    case_sensitive: bool,
    regex: bool,
    word: bool,
    count: Option<usize>,
    miss: bool,
    focus: bool,
    /// Enter and Esc of this frame belong to the search, not to another editor or a dialog.
    keys: bool,
}

impl Search {
    fn editor_id() -> egui::Id {
        egui::Id::new("terminal-search-query")
    }
}

pub struct TerminalApp {
    desk: Workspace,
    cfg: Settings,
    path: Option<PathBuf>,
    /// Retain the original location for export protection when normal saves
    /// are disabled after a settings read error.
    unreadable_settings: Option<PathBuf>,
    docks: docks::Docks,
    focus_mode: focus::Mode,
    files: files::Files,
    file_job: Option<files::Job>,
    sender: sender::Sender,
    command_bar: command_bar::Bar,
    suggestions: suggestion::Suggestions,
    correction: Option<correction::Correction>,
    assistant: assistant::Assistant,
    mcp: mcp::State,
    find: Option<Search>,
    dialog: Option<Dialog>,
    notice: Option<(String, Instant)>,
    preedit: String,
    blink_start: Instant,
    /// The pointer stays hidden from the last key until it moves.
    typing: bool,
    last_focus: Option<u64>,
    /// The sessions closed last, newest first. They are not saved.
    recent: Vec<Target>,
    click_input: Vec<(egui::Pos2, Event)>,
    title: String,
    reveal_tab: bool,
    on_top: bool,
    enter_down: bool,
    /// Frame that issued RequestPaste. eframe delivers its result asynchronously.
    paste_requested: Option<u64>,
    quitting: bool,
    #[cfg(target_os = "macos")]
    menu: Option<menu::Native>,
}

// On Windows, egui reports Ctrl+Insert as the same event as Ctrl+C.
fn insert_pressed() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetKeyState(key: i32) -> i16;
        }
        const VK_INSERT: i32 = 0x2d;
        // SAFETY: GetKeyState takes a plain virtual key code and has no preconditions.
        unsafe { GetKeyState(VK_INSERT) < 0 }
    }
    #[cfg(not(windows))]
    false
}

impl TerminalApp {
    pub fn new(ctx: &Context) -> Self {
        let lang = crate::Language::default();
        let mut app = Self::load_settings(ctx, Settings::path(), lang);
        // Only the real application reads shell history and the credential store.
        app.suggestions.home = dirs::home_dir();
        app.mcp.directory = crate::mcp::Server::local_dir().ok();
        if app.path.is_some() {
            app.assistant.vault = std::sync::Arc::new(crate::ai::credentials::System::default());
        }
        #[cfg(target_os = "macos")]
        match menu::Native::new(ctx, &app.cfg) {
            Ok(menu) => app.menu = Some(menu),
            Err(e) => app.notify(crate::language::local_format!(
                lang,
                "Unable to initialize the system menu · {e}",
                "无法初始化系统菜单 · {e}"
            )),
        }
        app
    }

    fn load_settings(ctx: &Context, path: Option<PathBuf>, lang: crate::Language) -> Self {
        let saved = path.as_ref().map(|p| Settings::read(p)).unwrap_or_else(|| {
            Err(lang
                .pick("Cannot find the settings directory.", "无法确定配置目录")
                .into())
        });
        match saved {
            Ok(cfg) => Self::start(ctx, cfg, path),
            Err(e) => {
                let mut app = Self::start(ctx, Settings::default(), None);
                app.settings_error(path, e);
                app
            }
        }
    }

    fn settings_error(&mut self, path: Option<PathBuf>, error: String) {
        self.unreadable_settings = path;
        self.dialog = Some(Dialog::Error(crate::language::local_format!(
            self.cfg.language,
            "{error}\nUsing defaults for this session. The original settings file is unchanged.",
            "{error}\n本次使用默认设置，原文件将保留。"
        )));
    }

    fn protected_settings(&self) -> Option<&std::path::Path> {
        self.path.as_deref().or(self.unreadable_settings.as_deref())
    }

    pub fn start(ctx: &Context, cfg: Settings, path: Option<PathBuf>) -> Self {
        cfg.language.install(ctx);
        icons::session::install(ctx, path.as_deref());
        theme::setup(ctx, cfg.theme);
        #[cfg(target_os = "macos")]
        ctx.with_plugin::<core_text::NativeText, _>(|font| font.terminal_size = cfg.font_size);
        let mut desk = Workspace::default();
        desk.next_tab = cfg.interface.next_tab;
        desk.integration = path
            .as_ref()
            .map(|path| path.with_file_name("shell-integration"));
        let mut files = files::Files::default();
        files.set_hidden(ctx, cfg.interface.hidden_files);
        desk.open_in(local(&cfg, cfg.shell), &cfg, ctx, None, Group::Shell);
        // Only local shells are restored, for the same reason as below.
        if cfg.interface.restore_shells {
            for &shell in &cfg.interface.last_shells {
                if shell == Shell::Login || Shell::installed().any(|s| s == shell) {
                    desk.open(local(&cfg, shell), &cfg, ctx, None);
                }
            }
        } else if cfg.interface.startup_shell {
            // Only local shell variants are accepted. Restoring a preference must
            // never implicitly initiate an SSH/SFTP connection.
            for (slot, shell) in cfg.interface.startup_sessions.iter().enumerate() {
                if let Some(shell) = shell.or_else(|| (slot == 0).then_some(cfg.shell)) {
                    desk.open(local(&cfg, shell), &cfg, ctx, None);
                }
            }
        }
        let mut app = Self {
            desk,
            cfg,
            path,
            unreadable_settings: None,
            docks: Default::default(),
            focus_mode: Default::default(),
            files,
            file_job: None,
            sender: Default::default(),
            command_bar: Default::default(),
            suggestions: Default::default(),
            correction: None,
            assistant: Default::default(),
            mcp: Default::default(),
            dialog: None,
            find: None,
            notice: None,
            preedit: String::new(),
            blink_start: Instant::now(),
            typing: false,
            last_focus: None,
            recent: Vec::new(),
            click_input: Vec::new(),
            title: String::new(),
            reveal_tab: true,
            on_top: false,
            enter_down: false,
            paste_requested: None,
            quitting: false,
            #[cfg(target_os = "macos")]
            menu: None,
        };
        app.load_command_history();
        app
    }

    fn editing(ctx: &Context) -> bool {
        ctx.memory(|m| m.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
    }

    fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), Instant::now()));
    }

    /// The theme on screen. An open Preferences window previews its choice.
    fn theme(&self) -> crate::Theme {
        match &self.dialog {
            Some(Dialog::Preferences { draft, .. }) => draft.theme,
            _ => self.cfg.theme,
        }
    }

    #[cfg(target_os = "macos")]
    fn opacity(&self) -> f32 {
        match &self.dialog {
            Some(Dialog::Preferences { draft, .. }) => draft.interface.opacity,
            _ => self.cfg.interface.opacity,
        }
    }

    fn save(&mut self, ctx: &Context, next: Settings) -> Result<(), String> {
        let lang = next.language;
        let history = self.prepare_history(&next).map_err(|e| e.text(lang))?;
        let mut next = next;
        if let Some(path) = &self.path {
            // Another window may have changed the sessions since.
            next = next
                .save_changes(path, &self.cfg)
                .map_err(|e| e.text(lang))?;
        } else {
            self.notify(lang.pick(
                "Changes apply to this window only.",
                "本次更改仅在当前窗口生效",
            ));
        }
        if self.cfg.language != next.language {
            next.language.install(ctx);
            ctx.request_repaint();
        }
        #[cfg(target_os = "macos")]
        if (self.cfg.language != next.language || next.shortcuts_changed(&self.cfg))
            && let Some(menu) = &mut self.menu
            && let Err(e) = menu.rebuild(&next, false)
        {
            self.notify(e.to_string());
        }
        if self.cfg.interface.hidden_files != next.interface.hidden_files {
            self.files.set_hidden(ctx, next.interface.hidden_files);
        }
        self.switch_history(history, &next);
        self.desk.next_tab = next.interface.next_tab;
        theme::apply(ctx, next.theme);
        if (self.cfg.scrollback, self.cfg.cursor, self.cfg.blink)
            != (next.scrollback, next.cursor, next.blink)
        {
            for pane in self.desk.panes.values() {
                if let Ok(session) = &pane.session {
                    session.reconfigure(&next);
                }
            }
        }
        #[cfg(target_os = "macos")]
        ctx.with_plugin::<core_text::NativeText, _>(|font| font.terminal_size = next.font_size);
        if self.cfg.ai != next.ai {
            self.suggestions.reset();
            self.correction = None;
        }
        self.cfg = next;
        Ok(())
    }

    fn open(&mut self, ctx: &Context, target: Target, axis: Option<Axis>) {
        self.open_with(ctx, target, axis, None);
    }

    fn open_with(
        &mut self,
        ctx: &Context,
        target: Target,
        axis: Option<Axis>,
        password: Option<String>,
    ) {
        let url = target.url();
        self.recent.retain(|other| other.url() != url);
        self.desk
            .insert(target, &self.cfg, ctx, axis, Group::Main, password);
        self.reveal_active();
        self.find = None;
    }

    /// Save a new session and open it. The password is not part of the session.
    fn connect_new(&mut self, ctx: &Context, server: Server, password: Option<String>) {
        if !self.cfg.servers.contains(&server) {
            let mut cfg = self.cfg.clone();
            cfg.servers.push(server.clone());
            // Connect even if the settings cannot be written.
            if let Err(e) = self.save(ctx, cfg) {
                self.notify(e);
            }
        }
        self.open_with(ctx, Target::Remote(server.protocol, server), None, password);
    }

    fn close(&mut self, ctx: &Context, id: u64, whole: bool) {
        let closed = match self.desk.tab_of(id) {
            Some(tab) if whole => tab.root.ids(),
            _ => vec![id],
        };
        for pane in closed.iter().filter_map(|id| self.desk.panes.get(id)) {
            let target = pane.target.clone();
            self.recent.retain(|other| other.url() != target.url());
            self.recent.insert(0, target);
        }
        self.recent.truncate(10);
        self.desk.close(id, whole);
        self.command_bar.retain_panes(ctx, &self.desk);
        if self.desk.active_id().is_none() {
            self.desk.focused = if self.docks.layout.bottom
                && !self.docks.layout.sending
                && self.desk.current(Group::Shell).is_some()
            {
                Group::Shell
            } else {
                Group::Main
            };
            self.docks.layout.expanded = false;
        }
        self.reveal_tab = true;
        self.find = None;
    }

    fn reveal_active(&mut self) {
        if self.desk.focused == Group::Shell {
            self.docks.layout.bottom = true;
            self.docks.layout.sending = false;
        } else {
            self.docks.layout.expanded = false;
        }
        self.reveal_tab = true;
    }

    fn active(&self) -> Option<&Session> {
        self.desk.active()?.session.as_ref().ok()
    }

    fn input(&mut self, bytes: Vec<u8>) {
        if !bytes.is_empty()
            && let Some(session) = self.active()
        {
            session.input(bytes);
            self.blink_start = Instant::now();
            self.typing = true;
        }
    }

    fn paste(&mut self, text: String) {
        if let Some(id) = self.desk.active_id()
            && self.desk.panes[&id].live()
        {
            if self.reviews_paste(&text) {
                self.dialog = Some(Dialog::Paste {
                    id,
                    text,
                    delivery: None,
                });
            } else if let Some(session) = self.active() {
                session.paste(&text);
            }
        }
    }

    /// Large or multi-line text is shown first, unless Preferences turn that off for
    /// the screen in use. A very large paste is always shown.
    fn reviews_paste(&self, text: &str) -> bool {
        let alternate = self
            .active()
            .is_some_and(|s| s.mode().contains(TermMode::ALT_SCREEN));
        let wanted = if alternate {
            self.cfg.interface.confirm_paste_alternate
        } else {
            self.cfg.interface.confirm_paste
        };
        command::review_paste(text) && (wanted || text.len() > command::LARGE_PASTE)
    }

    fn insert_paths(&mut self, paths: Vec<PathBuf>) {
        let lang = self.cfg.language;
        let Some(pane) = self.desk.active() else {
            return;
        };
        let quoting = match pane.target {
            Target::Local(shell, ..) => shell.quoting(),
            Target::Remote(Protocol::Sftp, _) => input::Quoting::Sftp,
            Target::Remote(Protocol::Ssh, _) => {
                self.notify(lang.pick(
                    "Open an SFTP session before uploading a file.",
                    "请先打开 SFTP 会话再上传文件",
                ));
                return;
            }
        };
        if quoting == input::Quoting::Sftp {
            if paths.len() != 1 {
                self.notify(lang.pick(
                    "Select one file at a time for SFTP.",
                    "SFTP 每次请选择一个文件",
                ));
                return;
            }
            let Some(path) = paths[0].to_str() else {
                self.notify(lang.pick("The path is not valid UTF-8.", "路径不是有效的 UTF-8"));
                return;
            };
            self.transfer(Direction::Upload, Some(path.into()));
            return;
        }
        let mut args = Vec::new();
        for path in paths {
            let Some(text) = path.to_str() else {
                self.notify(lang.pick("The path is not valid UTF-8.", "路径不是有效的 UTF-8"));
                return;
            };
            match input::file_arg(text, quoting, lang) {
                Ok(arg) => args.push(arg),
                Err(e) => {
                    self.notify(e);
                    return;
                }
            }
        }
        if args.is_empty() {
            return;
        }
        self.paste(format!("{} ", args.join(" ")));
    }

    fn transfer(&mut self, direction: Direction, file: Option<String>) {
        let lang = self.cfg.language;
        let Some(id) = self.desk.active_id() else {
            return;
        };
        let pane = &self.desk.panes[&id];
        if !pane.live() || !matches!(pane.target, Target::Remote(Protocol::Sftp, _)) {
            self.notify(lang.pick("Open an SFTP session first.", "请先打开 SFTP 会话"));
            return;
        }
        let local = match direction {
            Direction::Upload => file.unwrap_or_default(),
            Direction::Download => dirs::download_dir()
                .filter(|d| d.is_dir())
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_else(|| "~".into()),
        };
        self.dialog = Some(Dialog::Transfer {
            id,
            draft: Transfer {
                direction,
                local,
                remote: String::new(),
            },
            error: String::new(),
        });
    }

    // As in Windows Terminal, Ctrl+C copies a selection once and otherwise interrupts.
    fn control_copy(&mut self, ctx: &Context, cut: bool) {
        if cfg!(windows)
            && !cut
            && let Some(session) = self.active()
            && session.copy().is_some_and(|text| !text.is_empty())
        {
            self.run(ctx, Command::Copy);
            if let Some(session) = self.active() {
                session.grid.lock().selection = None;
            }
            return;
        }
        let (key, byte) = if cut { (Key::X, 0x18) } else { (Key::C, 3) };
        self.type_key(key, egui::Modifiers::CTRL, vec![byte]);
    }

    /// Shortcuts that work while an editor has the focus. The native macOS menu
    /// serves most of them itself.
    fn editor_shortcuts(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        use Command::*;
        shortcuts::filter_editor(&mut raw.events, |event| {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            match self.cfg.editor_shortcut(*key, *modifiers) {
                // The editor, the search bar or the command bar handles these itself.
                None
                | Some(
                    Copy | Paste | SelectAll | Clear | ClearScreen | SelectPromptInput(_)
                    | Cycle(_) | Select(_) | NextPane | FocusCommandBar | Assistant | Prediction(_)
                    | StepPrompt(_) | ScrollTop | ScrollBottom | ScrollPage(_),
                ) => true,
                Some(Find) if self.find.is_some() => {
                    if let Some(search) = &mut self.find {
                        search.focus = true;
                    }
                    false
                }
                Some(command)
                    if cfg!(target_os = "macos")
                        && !matches!(
                            command,
                            Recent(_) | NewWindow | FindSelection(_) | FindNext(_)
                        )
                        && !shortcuts::ALL
                            .iter()
                            .any(|b| b.command == command && b.modified(&self.cfg)) =>
                {
                    true
                }
                Some(command) => {
                    if self.dialog.is_none() {
                        self.run(ctx, command);
                    }
                    false
                }
            }
        });
        if self.dialog.is_some() {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
    }

    /// A context-specific shortcut that has nothing to act on must leave the
    /// original key to the terminal (notably Tab completion and Shift+Delete).
    fn dispatch_shortcut(
        &mut self,
        ctx: &Context,
        command: Command,
        key: Key,
        mods: egui::Modifiers,
    ) -> bool {
        match command {
            Command::Copy
                if key == Key::Delete
                    && mods == egui::Modifiers::SHIFT
                    && self.selected_text().is_none() =>
            {
                return false;
            }
            Command::Assistant if !self.cfg.ai.enabled || !self.cfg.ai.generation => return false,
            Command::Prediction(action) => {
                return self.preedit.is_empty() && self.use_prediction(action);
            }
            _ => self.run(ctx, command),
        }
        true
    }

    fn terminal_visible(&self) -> bool {
        let layout = self.docks.layout;
        match self.desk.focused {
            Group::Shell => layout.bottom && !layout.sending,
            Group::Main => !layout.bottom || !layout.expanded,
        }
    }

    fn keyboard(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        // egui drops the focus on Esc before anything is drawn. Look at it here.
        if let Some(search) = &mut self.find {
            let focused = ctx.memory(|m| m.focused());
            search.keys =
                self.dialog.is_none() && focused.is_none_or(|id| id == Search::editor_id());
        }
        if let Some(Dialog::Preferences {
            keyboard,
            draft,
            page: dialogs::Page::Shortcuts,
            ..
        }) = &mut self.dialog
        {
            keyboard.capture(draft, raw, self.cfg.language, ctx.input(|i| i.modifiers));
            return;
        }
        // egui never sees the keys that go to the terminal.
        let held = self.enter_down;
        for event in &raw.events {
            if let Event::Key {
                key: Key::Enter,
                pressed,
                ..
            } = event
            {
                self.enter_down = *pressed;
            }
        }
        if self.dialog.is_some() || self.files.keyboard(ctx, raw) || egui::Popup::is_any_open(ctx) {
            return;
        }
        if self.find.is_some() || Self::editing(ctx) {
            self.editor_shortcuts(ctx, raw);
            if self.dialog.is_some() {
                return;
            }
        }
        if self.find.is_some() {
            if let Some(index) = raw.events.iter().position(|e| {
                matches!(e, Event::Key { key, pressed: true, modifiers, .. }
                    if self.cfg.editor_shortcut(*key, *modifiers) == Some(Command::FocusCommandBar))
            }) {
                // Only the input after the shortcut belongs to the new editor.
                let text = shortcuts::companion_text(&raw.events[index])
                    && matches!(raw.events.get(index + 1), Some(Event::Text(_)));
                raw.events.drain(..=index + usize::from(text));
                self.edit_command(ctx, None);
                self.command_bar
                    .capture_switch(ctx, self.desk.active_id(), raw, &self.cfg);
            }
            return;
        }
        if Self::editing(ctx) {
            self.command_bar
                .capture_switch(ctx, self.desk.active_id(), raw, &self.cfg);
            self.assistant.capture(ctx, &self.cfg, raw);
            return;
        }
        if !self.terminal_visible()
            || (self.docks.layout.bottom && self.docks.layout.sending && self.sender.focus)
        {
            return;
        }
        // Process the prefix at the old focus. After a press, egui resolves the
        // new focus. A release in the same gesture must not discard typed text.
        let mut pointer = false;
        let mut primary = None;
        let mut consume = false;
        let mut local_edit = false;
        let mut skip_text = false;
        let mut clipboard = shortcuts::clipboard_chords(raw, ctx.input(|i| i.modifiers));
        raw.events.retain(|event| {
            if std::mem::take(&mut skip_text) && matches!(event, Event::Text(_)) {
                return false;
            }
            if local_edit {
                return true;
            }
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    if !pointer || *pressed {
                        primary = (*button == egui::PointerButton::Primary).then_some(*pos);
                    }
                    pointer = true;
                }
                Event::Touch { .. } => {
                    pointer = true;
                    primary = None;
                }
                _ => (),
            }
            let is_input = matches!(
                event,
                Event::Key { .. }
                    | Event::Text(_)
                    | Event::Ime(_)
                    | Event::Copy
                    | Event::Cut
                    | Event::Paste(_)
            );
            if pointer {
                if let Some(pos) = primary
                    && is_input
                    && !consume
                {
                    self.click_input.push((pos, event.clone()));
                }
                return true;
            }
            if !consume {
                match event {
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if let Some(command) = self.cfg.shortcut(*key, *modifiers)
                            && self.dispatch_shortcut(ctx, command, *key, *modifiers)
                        {
                            skip_text = shortcuts::Chord::event(*key, *modifiers).produces_text();
                            consume = self.dialog.is_some() || self.find.is_some();
                            local_edit = matches!(
                                command,
                                Command::FocusCommandBar
                                    | Command::Assistant
                                    | Command::FocusAddress
                                    | Command::FocusSessions
                            ) || (self.sender.focus
                                && self.docks.layout.sending
                                && self.docks.layout.bottom);
                        } else if *key == Key::Enter
                            && modifiers.is_none()
                            && let Some(id) = self.desk.active_id()
                            && !self.desk.panes[&id].live()
                        {
                            // Holding the key that ended the session must
                            // not start it again.
                            if held {
                                return false;
                            }
                            self.run(ctx, Command::Reconnect(id));
                        } else if self.preedit.is_empty() && self.correction_key(*key, *modifiers) {
                            // The correction took this key.
                        } else if self.preedit.is_empty()
                            && let Some(s) = self.active()
                        {
                            let bytes = s.key(*key, *modifiers);
                            self.type_key(*key, *modifiers, bytes);
                        }
                    }
                    Event::Text(text) if self.preedit.is_empty() => {
                        // macOS composes characters with Option. Elsewhere Alt is Meta.
                        if !cfg!(target_os = "macos") && raw.modifiers.alt {
                            self.input([b"\x1b", text.as_bytes()].concat());
                        } else {
                            local_edit = self.type_text(ctx, text);
                        }
                    }
                    Event::Ime(ImeEvent::Preedit(text)) => self.preedit.clone_from(text),
                    Event::Ime(ImeEvent::Commit(text)) => {
                        self.preedit.clear();
                        local_edit = self.type_text(ctx, text);
                    }
                    Event::Ime(ImeEvent::Disabled) => self.preedit.clear(),
                    Event::Copy | Event::Cut => {
                        let shortcuts::Chord { key, mods } =
                            clipboard.next().expect("clipboard event").chord;
                        if !cfg!(target_os = "macos")
                            && mods.ctrl
                            && !mods.shift
                            && key != Key::Insert
                        {
                            self.control_copy(ctx, *event == Event::Cut);
                        } else if mods.is_none() {
                            self.run(ctx, Command::Copy);
                        } else if let Some(command @ (Command::PasteSelection | Command::Copy)) =
                            self.cfg.shortcut(key, mods)
                        {
                            self.run(ctx, command);
                            consume = self.dialog.is_some();
                        }
                    }
                    Event::Paste(text) => {
                        let input = clipboard.next().expect("clipboard event");
                        // eframe drains the old requests before processing new
                        // viewport commands. Allow the intervening empty frame,
                        // but expire a request for an empty clipboard.
                        let requested = self.paste_requested.take().is_some_and(|sent| {
                            ctx.cumulative_frame_nr().saturating_sub(sent) <= 2
                        });
                        if !input.allows_paste(&self.cfg, requested) {
                            return false;
                        }
                        if self.cfg.paste_to_command_bar {
                            self.edit_command(ctx, Some(text));
                            local_edit = true;
                        } else {
                            self.paste(text.clone());
                        }
                        consume = self.dialog.is_some();
                    }
                    _ => (),
                }
            }
            !is_input
        });
        if local_edit {
            self.command_bar
                .capture_switch(ctx, self.desk.active_id(), raw, &self.cfg);
            self.assistant.capture(ctx, &self.cfg, raw);
        }
        if !pointer && !consume && !local_edit && !raw.dropped_files.is_empty() {
            self.insert_paths(
                raw.dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect(),
            );
        }
    }

    #[cfg(target_os = "macos")]
    fn recording_shortcut(&self) -> bool {
        matches!(&self.dialog, Some(Dialog::Preferences { keyboard, .. }) if keyboard.recording())
    }

    #[cfg(target_os = "macos")]
    fn keyboard_with_menu(&mut self, ctx: &Context, raw: &mut egui::RawInput, menu: &[Command]) {
        if self.recording_shortcut() {
            self.keyboard(ctx, raw);
            return;
        }
        // macOS delivers menu actions separately from winit's input. Local
        // editors and dialogs must claim a queued paste before the PTY sees it.
        // Actions that change the target must wait for the original pane.
        use Command::*;
        let live = self.desk.active().is_some_and(Pane::live);
        // The open session menu turns Command+D into a prefilled form.
        let saved = self.saved_menu_index(ctx).is_some();
        let takes_input = |cmd| {
            matches!(
                cmd,
                FocusCommandBar
                    | Assistant
                    | Find
                    | Connect
                    | Settings
                    | FocusSettings
                    | Help
                    | Quit
            ) || (live && matches!(cmd, ClosePane | CloseTab))
                || (saved && cmd == Split(Axis::Across))
        };
        let had_dialog = self.dialog.is_some();
        for &command in menu {
            if takes_input(command) {
                self.dispatch_menu(ctx, command);
            }
        }
        if !had_dialog && self.dialog.is_some() {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        self.keyboard(ctx, raw);
        for &command in menu {
            if !takes_input(command) {
                self.dispatch_menu(ctx, command);
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn dispatch_menu(&mut self, ctx: &Context, command: Command) {
        // The menu also takes Command+K from the file editor.
        if let Some(Dialog::Document(doc)) = &mut self.dialog
            && self.cfg.binding(command) == shortcuts::Chord::parse("Cmd+K")
        {
            doc.ask = true;
        }
        if self.dialog.is_some() && command != Command::Quit {
            return;
        }
        if command == Command::NextPane
            && self
                .desk
                .active_id()
                .is_some_and(|id| ctx.memory(|m| m.has_focus(command_bar::editor_id(id))))
        {
            self.command_bar.switch = Some(command);
        } else if command == Command::Split(Axis::Across)
            && let Some(index) = self.saved_menu_index(ctx)
        {
            // AppKit consumes the menu's Command+D before egui sees the key.
            egui::Popup::close_all(ctx);
            self.run(ctx, Command::DuplicateSaved(index));
        } else {
            self.run(ctx, command);
        }
    }

    fn update_focus(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused)
            && self.terminal_visible()
            && self.dialog.is_none()
            && self.find.is_none()
            && !Self::editing(ctx)
            && !egui::Popup::is_any_open(ctx);
        let next = if focused { self.desk.active_id() } else { None };
        if self.last_focus == next {
            return;
        }
        for (id, active) in [(self.last_focus, false), (next, true)] {
            if let Some(id) = id
                && let Some(pane) = self.desk.panes.get(&id)
                && let Ok(s) = &pane.session
            {
                s.grid.lock().is_focused = active;
                if s.mode().contains(TermMode::FOCUS_IN_OUT) {
                    s.write(if active { b"\x1b[I" } else { b"\x1b[O" }.to_vec());
                }
            }
        }
        self.preedit.clear();
        self.blink_start = Instant::now();
        self.last_focus = next;
        ctx.request_repaint();
    }
}

impl eframe::App for TerminalApp {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.mcp.server = None;
        self.desk.log_writers.finish();
    }

    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        self.click_input.clear();
        #[cfg(target_os = "macos")]
        {
            let mut menu = Vec::new();
            while let Some((command, new_session_key)) =
                self.menu.as_ref().and_then(menu::Native::next)
            {
                if new_session_key && self.dialog.is_none() && self.files.native_new_file(ctx) {
                    continue;
                }
                menu.push(command);
            }
            self.keyboard_with_menu(ctx, raw, &menu);
        }
        #[cfg(not(target_os = "macos"))]
        self.keyboard(ctx, raw);
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if let Some(Dialog::Preferences { keyboard, .. }) = &mut self.dialog
                && keyboard.recording()
            {
                // Some window managers send a separate close request for
                // Alt+F4. A gesture being recorded must never discard edits.
                keyboard.cancel();
            } else {
                self.run(ctx, Command::Quit);
            }
        }
        if ctx.input(|i| i.pointer.is_moving() || i.pointer.any_down()) {
            self.typing = false;
        }
        theme::apply(ctx, self.theme());
        #[cfg(target_os = "macos")]
        let opacity = self.opacity();
        #[cfg(target_os = "macos")]
        if let Some(menu) = &mut self.menu {
            menu.sync_opacity(opacity);
        }
        let p = Palette::new(ctx.style().visuals.dark_mode);
        let terminal = p.terminal(self.theme());
        let active = self.desk.active_id();
        let mut log_errors = Vec::new();
        for (&id, pane) in &mut self.desk.panes {
            if let Ok(s) = &mut pane.session {
                s.poll(|n| terminal.rgb(n));
                if let Some(error) = s.take_log_error() {
                    log_errors.push(format!(
                        "{} · {}",
                        pane.target.name(),
                        error.text(self.cfg.language)
                    ));
                }
                // The first prompt of a new session is not news.
                let news = s.take_output() && s.started.elapsed().as_secs() >= 2;
                pane.unread = active != Some(id) && (pane.unread || news);
            }
        }
        if !log_errors.is_empty() {
            self.notify(log_errors.join(" · "));
        }
        self.poll_mcp(ctx);
        self.poll_file_job(ctx);
        self.update_focus(ctx);
        self.suggest(ctx);
        self.check_line(ctx);
        let title = self
            .desk
            .current(Group::Main)
            .map(|tab| {
                let title = tab.title(&self.desk.panes[&tab.active]);
                let title: String = title
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(100)
                    .collect();
                format!("{title} - WindTermPlus")
            })
            .unwrap_or_else(|| "WindTermPlus".to_owned());
        if self.title != title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        let mut pending = None;
        self.chrome(ctx, p, &mut pending);
        // A native sidebar toggle may have hidden the Filer after input was
        // queued. Never replay a stale action when the panel reopens.
        self.files.discard_shortcut();

        let switch = self.command_bar.switch.take();
        if let Some(cmd) = pending {
            self.run(ctx, cmd);
        } else if let Some(cmd) = switch
            && self.dialog.is_none()
        {
            self.run(ctx, cmd);
            self.edit_command(ctx, None);
        }
        let queued = std::mem::take(&mut self.click_input);
        if !queued.is_empty()
            && let Some(id) = self.desk.active_id()
            && let Some(response) = ctx.read_response(screen::terminal_id(id))
            && (response.is_pointer_button_down_on()
                || response.clicked_by(egui::PointerButton::Primary))
        {
            // A double-click can carry several text events. Never replay events
            // associated with a different widget or pane at the final target.
            let events = queued
                .into_iter()
                .filter_map(|(pos, event)| response.interact_rect.contains(pos).then_some(event))
                .collect();
            self.keyboard(
                ctx,
                &mut egui::RawInput {
                    events,
                    modifiers: ctx.input(|i| i.modifiers),
                    ..Default::default()
                },
            );
        }
        self.show_assistant(ctx, p);
        self.dialogs(ctx, p);
        // Temporarily remove menu equivalents so an existing binding can be
        // recorded and checked, including Command+Q, without running it.
        #[cfg(target_os = "macos")]
        {
            let recording = self.recording_shortcut();
            if let Some(menu) = &mut self.menu
                && menu.recording != recording
                && let Err(e) = menu.rebuild(&self.cfg, recording)
            {
                self.notify(e.to_string());
            }
        }
        self.send_next(ctx);
        self.notice(ctx, p);
    }
}
#[cfg(test)]
mod tests;
