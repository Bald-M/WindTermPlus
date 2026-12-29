use super::*;
use egui::{Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    New,
    DockShell,
    ToggleRight,
    ToggleBottom,
    ToggleQuick,
    TogglePanel(docks::Panel),
    FocusMode,
    FocusSettings,
    Fullscreen,
    ScrollTop,
    ScrollBottom,
    FocusCommandBar,
    Assistant,
    ShowSender,
    ShowShell,
    DismissTool,
    ToggleTime,
    ToggleNumbers,
    ToggleHiddenFiles,
    NewShell(Shell),
    Folder,
    Connect,
    ProfilesDirectory,
    EditDefaults,
    Edit(usize),
    DuplicateSaved(usize),
    MoveSaved(usize),
    Delete(usize),
    Saved(usize, Protocol),
    /// Shows a tab without moving the keyboard to its group.
    HoverTab(u64),
    /// Moves a tab to the place of another one.
    MoveTab(usize, usize),
    /// Whether a pane shows its text without the colours of a scheme.
    Plain(u64, bool),
    /// Index into the sessions closed since the start.
    Recent(usize),
    ClearRecent,
    Sftp,
    Upload,
    Download,
    ToggleSidebar,
    Focus(u64),
    Select(usize),
    Cycle(isize),
    NextPane,
    Maximize,
    Duplicate(u64),
    ClosePane,
    CloseTab,
    Close(u64, bool),
    Disconnect(u64),
    Reconnect(u64),
    Rename(u64),
    Split(Axis),
    Settings,
    Help,
    Find,
    Copy,
    Paste,
    SelectAll,
    Clear,
    ClearScreen,
    ClearAll,
    ResetTerminal,
    CopyPromptInput(Option<i32>),
    SelectPromptInput(Option<i32>),
    LogSettings(usize),
    Highlight(usize),
    HighlightEditor,
    ResetHighlights,
    Zoom(i8),
    /// Open the selected text in one of the search engines from Preferences.
    SearchOnline(usize),
    Quit,
    NewWindow,
    Project,
    DockShellAs(Shell),
    FocusAddress,
    FocusSessions,
    CloseTabs(Others),
    CopyName(u64),
    CopyUrl(u64),
    PasteSelection,
    CancelSelection,
    /// Search with the previous query. True goes backwards.
    FindNext(bool),
    FindSelection(bool),
    /// Positive pages go back in the scrollback.
    ScrollPage(i8),
    StepPrompt(i8),
    /// The Sender tab of the bottom panel, or else the Shell tab.
    ToggleTool(bool),
    ToggleMenu,
    ToggleStatus,
    ToggleCaretLine,
    ToggleWrapSymbols,
    ToggleOnTop,
    /// Percent
    Opacity(u8),
}

/// The tabs that a command closes together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Others {
    All(Group),
    But(u64),
    After(u64),
}

pub(super) fn shortcut(key: Key, mods: Modifiers) -> Option<Command> {
    use Command::*;
    if key == Key::Tab && mods.ctrl {
        return Some(Cycle(if mods.shift { -1 } else { 1 }));
    }
    match key {
        Key::Slash | Key::Questionmark if mods.ctrl && mods.shift && !mods.mac_cmd && !mods.alt => {
            return Some(SelectPromptInput(None));
        }
        Key::F3 if mods.alt && !mods.ctrl && !mods.mac_cmd => return Some(FindNext(mods.shift)),
        Key::F4 if mods.alt && !mods.shift => return Some(Quit),
        Key::Insert if mods == Modifiers::SHIFT => return Some(Paste),
        Key::Delete if mods == Modifiers::SHIFT => return Some(Copy),
        _ => (),
    }
    if !mods.mac_cmd && (cfg!(target_os = "macos") || !mods.ctrl || !mods.shift) {
        return None;
    }
    // Elsewhere Ctrl+Shift stands for Command, and Alt for the additional Shift.
    let extra = if mods.mac_cmd { mods.shift } else { mods.alt };
    Some(match key {
        Key::T if extra => Recent(0),
        Key::T => New,
        Key::F3 => FindSelection(extra),
        Key::N if extra => NewWindow,
        Key::N => Connect,
        Key::X if extra => PasteSelection,
        Key::ArrowLeft if extra => StepPrompt(-1),
        Key::ArrowRight if extra => StepPrompt(1),
        Key::O => Folder,
        Key::B if extra => ToggleBottom,
        Key::B => ToggleSidebar,
        Key::F if extra => FocusMode,
        Key::F => Find,
        Key::Comma => Settings,
        Key::Slash | Key::Questionmark => Help,
        Key::Q => Quit,
        Key::D => Split(if extra { Axis::Down } else { Axis::Across }),
        Key::W => {
            if extra {
                CloseTab
            } else {
                ClosePane
            }
        }
        Key::Enter => Maximize,
        Key::CloseBracket | Key::CloseCurlyBracket => NextPane,
        Key::Equals | Key::Plus => Zoom(1),
        Key::Minus => Zoom(-1),
        Key::Num0 => Zoom(0),
        Key::Num1 | Key::Exclamationmark => Select(0),
        Key::Num2 => Select(1),
        Key::Num3 => Select(2),
        Key::Num4 => Select(3),
        Key::Num5 => Select(4),
        Key::Num6 => Select(5),
        Key::Num7 => Select(6),
        Key::Num8 => Select(7),
        Key::Num9 => Select(8),
        Key::L if mods.mac_cmd && mods.shift => Clear,
        // Keep Ctrl+Shift+L for editing on other platforms.
        Key::L if mods.mac_cmd && mods.alt => FocusCommandBar,
        Key::L if !mods.mac_cmd && !mods.alt => FocusCommandBar,
        Key::L => ClearScreen,
        Key::K => Clear,
        Key::A => SelectAll,
        Key::C => Copy,
        Key::V => Paste,
        _ => return None,
    })
}

/// Labels are written with macOS symbols and translated for other keyboards.
pub(super) fn keys(label: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(target_os = "macos") {
        return label.into();
    }
    other_keys(label).into()
}

fn other_keys(label: &str) -> String {
    [
        ("⌘⌥L", "Ctrl+Shift+L"),
        ("⇧⌘", "Ctrl+Shift+Alt+"),
        ("Meta+Shift+", "Ctrl+Shift+Alt+"),
        ("⇧⌃", "Ctrl+Shift+"),
        ("⌘", "Ctrl+Shift+"),
        ("Meta+", "Ctrl+Shift+"),
        ("⌃", "Ctrl+"),
        ("⇧", "Shift+"),
    ]
    .iter()
    .fold(label.to_owned(), |text, (mac, other)| {
        text.replace(mac, other)
    })
}

pub(super) const LARGE_PASTE: usize = 4096;

pub(super) fn review_paste(text: &str) -> bool {
    text.contains(['\r', '\n']) || text.len() > LARGE_PASTE
}
impl TerminalApp {
    pub(super) fn run(&mut self, ctx: &Context, cmd: Command) {
        let lang = self.cfg.language;
        use Command::*;
        let active = self.desk.active_id();
        match cmd {
            New => self.open(ctx, local(&self.cfg, self.cfg.shell), None),
            NewShell(shell) => self.open(ctx, local(&self.cfg, shell), None),
            Folder => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title(lang.pick(
                        "Choose the terminal working directory",
                        "选择终端的工作目录",
                    ))
                    .pick_folder()
                {
                    self.open(
                        ctx,
                        Target::Local(self.cfg.shell, dir, self.cfg.session_defaults.local.clone()),
                        None,
                    );
                }
            }
            Recent(index) => {
                if let Some(target) = self.recent.get(index).cloned() {
                    self.open(ctx, target, None);
                }
            }
            ClearRecent => self.recent.clear(),
            DockShell => self.run(ctx, DockShellAs(self.cfg.shell)),
            DockShellAs(shell) => {
                self.desk
                    .open_in(local(&self.cfg, shell), &self.cfg, ctx, None, Group::Shell);
                self.reveal_active();
            }
            ToggleSidebar => {
                if let Some(m) = docks::open_monitor(&mut self.desk) {
                    m.hidden ^= true;
                } else {
                    self.docks.toggle_side(true);
                }
            }
            ToggleRight => self.docks.toggle_side(false),
            TogglePanel(panel) => self.docks.toggle_panel(panel),
            FocusCommandBar => self.edit_command(ctx, None),
            Assistant => self.open_assistant(ctx),
            ToggleQuick => self.docks.layout.quick = !self.docks.layout.quick,
            ToggleTime => self.docks.timestamp = !self.docks.timestamp,
            ToggleNumbers => self.docks.numbers = !self.docks.numbers,
            ToggleHiddenFiles | ToggleCaretLine | ToggleWrapSymbols | Opacity(_) => {
                let mut next = self.cfg.clone();
                match cmd {
                    ToggleCaretLine => next.interface.caret_line ^= true,
                    ToggleWrapSymbols => next.interface.show_wrap ^= true,
                    Opacity(percent) => {
                        next.interface.opacity = (f32::from(percent) / 100.).clamp(0.2, 1.);
                    }
                    _ => next.interface.hidden_files ^= true,
                }
                if let Err(error) = self.save(ctx, next) {
                    self.dialog = Some(Dialog::Error(error));
                }
            }
            ToggleBottom | DismissTool | ShowSender | ShowShell => {
                let show = match cmd {
                    ToggleBottom => !self.docks.layout.bottom,
                    DismissTool => false,
                    _ => true,
                };
                self.docks.layout.bottom = show;
                if cmd == ShowSender || cmd == ShowShell {
                    self.docks.layout.sending = cmd == ShowSender;
                    self.sender.focus = self.docks.layout.sending;
                }
                if !show || self.docks.layout.sending {
                    self.desk.focused = Group::Main;
                    self.docks.layout.expanded = false;
                } else if self.desk.current(Group::Shell).is_some() {
                    self.desk.focused = Group::Shell;
                } else {
                    self.run(ctx, DockShell);
                }
            }
            ToggleTool(sender) => {
                let layout = self.docks.layout;
                self.run(
                    ctx,
                    if layout.bottom && layout.sending == sender {
                        DismissTool
                    } else if sender {
                        ShowSender
                    } else {
                        ShowShell
                    },
                );
            }
            ToggleMenu => self.docks.layout.menu ^= true,
            ToggleStatus => self.docks.layout.status ^= true,
            ToggleOnTop => {
                self.on_top ^= true;
                self.apply_window_level(ctx, self.on_top);
            }
            NewWindow => {
                let started = std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).spawn())
                    .map(|mut child| std::thread::spawn(move || child.wait()));
                if let Err(e) = started {
                    self.notify(crate::language::local_format!(
                        lang,
                        "Could not open a new window: {e}",
                        "无法打开新窗口：{e}"
                    ));
                }
            }
            Project => ctx.open_url(egui::OpenUrl::new_tab(
                "https://github.com/kingToolbox/WindTerm",
            )),
            FocusAddress => {
                self.docks.layout.toolbar = true;
                self.docks.address.clear();
                ctx.memory_mut(|m| {
                    m.request_focus(chrome::address_id(
                        self.desk.current(Group::Main).map(|tab| tab.active),
                    ))
                });
            }
            FocusSessions => {
                self.docks.show_sessions();
                self.docks.focus_filter = true;
            }
            FocusMode => self.toggle_focus(ctx),
            FocusSettings => self.dialog = Some(Dialog::Focus(self.focus_mode.profile)),
            Fullscreen => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
            )),
            ScrollTop | ScrollBottom => {
                if let Some(s) = self.active() {
                    s.grid.lock().scroll_display(if cmd == ScrollTop {
                        Scroll::Top
                    } else {
                        Scroll::Bottom
                    });
                }
            }
            ScrollPage(pages) => {
                if let Some(s) = self.active() {
                    s.grid.lock().scroll_display(if pages > 0 {
                        Scroll::PageUp
                    } else {
                        Scroll::PageDown
                    });
                }
            }
            StepPrompt(step) => {
                if let Some(s) = self.active() {
                    s.step_command(step > 0);
                }
            }
            ProfilesDirectory => {
                #[cfg(windows)]
                let opener =
                    crate::connection::windows_path("SystemRoot", r"C:\Windows", "explorer.exe");
                #[cfg(not(windows))]
                let opener = if cfg!(target_os = "macos") {
                    "/usr/bin/open"
                } else {
                    "xdg-open"
                };
                // Some openers run until the file manager closes, and Explorer always
                // reports failure, so only a missing program is an error.
                if let Some(dir) = self.path.as_ref().and_then(|path| path.parent())
                    && std::process::Command::new(opener)
                        .arg(dir)
                        .spawn()
                        .map(|mut child| std::thread::spawn(move || child.wait()))
                        .is_err()
                {
                    self.dialog = Some(Dialog::Error(
                        lang.pick(
                            "Could not open the profiles directory.",
                            "无法打开配置目录。",
                        )
                        .into(),
                    ));
                }
            }
            Connect | Edit(_) | LogSettings(_) | DuplicateSaved(_) | MoveSaved(_)
            | EditDefaults => {
                let mut form = dialogs::ConnectionForm::new(&self.cfg);
                let (mode, draft) = match cmd {
                    Edit(i) | LogSettings(i) | MoveSaved(i) | DuplicateSaved(i) => {
                        let Some(server) = self.cfg.servers.get(i) else {
                            return;
                        };
                        if cmd == DuplicateSaved(i) {
                            let mut copy = server.clone();
                            copy.name =
                                format!("{} {}", server.label(), lang.pick("(Copy)", "（副本）"));
                            (SessionEdit::New, copy)
                        } else {
                            if cmd == LogSettings(i) {
                                form.page = dialogs::Page::Logging;
                            }
                            form.focus_group = cmd == MoveSaved(i);
                            (SessionEdit::Saved(i), server.clone())
                        }
                    }
                    EditDefaults => (
                        SessionEdit::Defaults { parent: None },
                        self.cfg.session_defaults.draft(),
                    ),
                    _ => (SessionEdit::New, self.cfg.session_defaults.draft()),
                };
                self.dialog = Some(Dialog::Server {
                    form: Box::new(form),
                    mode,
                    draft,
                    error: String::new(),
                    focus: true,
                });
            }
            Delete(i) => {
                if i < self.cfg.servers.len() {
                    self.dialog = Some(Dialog::Delete(i))
                }
            }
            Saved(index, protocol) => {
                if let Some(server) = self.cfg.servers.get(index)
                    && (protocol != Protocol::Sftp || server.options.sftp)
                {
                    self.open(ctx, Target::Remote(protocol, server.clone()), None);
                }
            }
            Sftp => {
                if let Some(server) = self.desk.active().and_then(|p| p.target.sftp_source()) {
                    self.open(ctx, Target::Remote(Protocol::Sftp, server.clone()), None);
                }
            }
            Upload => self.transfer(Direction::Upload, None),
            Download => self.transfer(Direction::Download, None),
            HoverTab(id) => {
                self.desk.select(id);
                self.reveal_tab = true;
            }
            MoveTab(from, to) => {
                self.desk.move_tab(from, to);
                self.reveal_tab = true;
            }
            Plain(id, plain) => {
                if let Some(pane) = self.desk.panes.get_mut(&id) {
                    pane.plain = plain;
                }
            }
            Focus(id) => {
                self.desk.focus(id);
                self.reveal_active();
            }
            Select(_) | Cycle(_) => {
                let group = self.desk.focused;
                let ids: Vec<_> = self
                    .desk
                    .tabs
                    .iter()
                    .filter(|t| t.group == group)
                    .map(|t| t.active)
                    .collect();
                let index = match cmd {
                    Select(idx) => idx,
                    Cycle(dir) if !ids.is_empty() => {
                        let current = ids.iter().position(|id| Some(*id) == active).unwrap_or(0);
                        (current as isize + dir).rem_euclid(ids.len() as isize) as usize
                    }
                    _ => return,
                };
                if let Some(&id) = ids.get(index) {
                    self.run(ctx, Focus(id));
                }
            }
            NextPane => self.desk.cycle_pane(1),
            Maximize => {
                if let Some(tab) = self.desk.active_tab_mut()
                    && matches!(tab.root, Node::Split { .. })
                {
                    tab.maximized = !tab.maximized;
                }
            }
            Duplicate(id) => {
                if let Some(tab) = self.desk.tabs.iter().find(|t| t.root.ids().contains(&id)) {
                    let target = self.desk.panes[&id].target.clone();
                    self.desk.open_in(target, &self.cfg, ctx, None, tab.group);
                    self.reveal_active();
                }
            }
            Disconnect(id) => {
                if self.desk.panes.get(&id).is_some_and(Pane::live) {
                    self.dialog = Some(Dialog::Disconnect(id));
                }
            }
            Reconnect(id) => {
                if let Some(pane) = self.desk.panes.get_mut(&id)
                    && !pane.live()
                {
                    let (copy, plain) = (pane.copy, pane.plain);
                    *pane = Pane::new(
                        pane.target.clone(),
                        &self.cfg,
                        ctx,
                        self.desk.integration.as_deref(),
                        &mut self.desk.log_writers,
                    );
                    pane.copy = copy;
                    pane.plain = plain;
                    self.last_focus = None;
                }
            }
            Split(axis) => {
                let target = self
                    .desk
                    .active()
                    .map(|p| p.target.clone())
                    .unwrap_or_else(|| local(&self.cfg, self.cfg.shell));
                self.open(ctx, target, Some(axis));
            }
            ClosePane | CloseTab => {
                if let Some(id) = active {
                    self.run(ctx, Close(id, cmd == CloseTab));
                } else {
                    self.run(ctx, Quit);
                }
            }
            Close(id, whole) => {
                let Some(tab) = self.desk.tabs.iter().find(|t| t.root.ids().contains(&id)) else {
                    return;
                };
                let live = if whole {
                    tab.root.ids().iter().any(|k| self.desk.panes[k].live())
                } else {
                    self.desk.panes[&id].live()
                };
                if live && self.cfg.interface.confirm_tab {
                    self.dialog = Some(Dialog::ConfirmClose(Some((id, whole))));
                } else {
                    self.close(ctx, id, whole);
                }
            }
            CloseTabs(which) => {
                let group = match which {
                    Others::All(group) => group,
                    Others::But(id) | Others::After(id) => {
                        let Some(tab) = self.desk.tab_of(id) else {
                            return;
                        };
                        tab.group
                    }
                };
                let mut ids: Vec<_> = self
                    .desk
                    .tabs
                    .iter()
                    .filter(|t| t.group == group)
                    .map(|t| t.root.ids())
                    .collect();
                match which {
                    Others::All(_) => (),
                    Others::But(id) => ids.retain(|tab| !tab.contains(&id)),
                    Others::After(id) => {
                        let at = ids.iter().position(|tab| tab.contains(&id));
                        ids.drain(..=at.unwrap_or(0));
                    }
                }
                let live = ids.iter().flatten().any(|id| self.desk.panes[id].live());
                let ids: Vec<_> = ids.iter().map(|tab| tab[0]).collect();
                if live && self.cfg.interface.confirm_tab {
                    self.dialog = Some(Dialog::CloseTabs(ids));
                } else {
                    self.close_tabs(ctx, &ids);
                }
            }
            CopyName(id) => {
                if let Some(tab) = self.desk.tab_of(id) {
                    ctx.copy_text(tab.title(&self.desk.panes[&id]));
                }
            }
            CopyUrl(id) => {
                if let Some(pane) = self.desk.panes.get(&id) {
                    ctx.copy_text(pane.target.url());
                }
            }
            Rename(id) => {
                if let Some(tab) = self.desk.tabs.iter().find(|t| t.root.ids().contains(&id)) {
                    self.dialog = Some(Dialog::Rename {
                        id,
                        name: tab.custom_title.clone(),
                        focus: true,
                    });
                }
            }
            Quit => {
                if self.cfg.interface.confirm_quit && self.desk.panes.values().any(Pane::live) {
                    self.dialog = Some(Dialog::ConfirmClose(None));
                } else {
                    self.quit(ctx);
                }
            }
            Help => self.dialog = Some(Dialog::Help),
            Settings => {
                dialogs::reset_engines(ctx);
                self.dialog = Some(Dialog::Preferences {
                    page: Default::default(),
                    window: dialogs::PanelSize::preferences(self.cfg.language),
                    draft: Box::new(self.cfg.clone()),
                    error: String::new(),
                    assistant: Box::new(dialogs::AssistantForm::new(self.assistant.vault.clone())),
                })
            }
            Find => {
                if self.active().is_some() {
                    self.find.get_or_insert_with(Search::default).focus = true;
                    ctx.memory_mut(|m| m.request_focus(Search::editor_id()));
                }
            }
            Copy => {
                if let Some(text) = self
                    .active()
                    .and_then(Session::copy)
                    .filter(|s| !s.is_empty())
                {
                    ctx.copy_text(text);
                    self.notify(lang.pick("Selection copied", "已复制选中内容"));
                }
            }
            PasteSelection => {
                if let Some(text) = self.selected_text() {
                    self.paste(text);
                }
            }
            CancelSelection => {
                if let Some(s) = self.active() {
                    s.grid.lock().selection = None;
                }
            }
            FindNext(backwards) => {
                if self.find.is_some() {
                    self.seek(backwards, true, false);
                } else {
                    self.run(ctx, Find);
                }
            }
            FindSelection(backwards) => {
                if let Some(text) = self.selected_text()
                    && !text.contains('\n')
                {
                    let search = self.find.get_or_insert_with(|| Search {
                        focus: true,
                        ..Default::default()
                    });
                    search.query = text;
                    search.regex = false;
                    self.seek(backwards, true, false);
                }
            }
            Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            SelectAll => {
                if let Some(s) = self.active() {
                    s.select_all();
                }
            }
            CopyPromptInput(row) | SelectPromptInput(row) => {
                if let Some(text) = self
                    .active()
                    .and_then(|s| s.command_at(row, matches!(cmd, SelectPromptInput(_))))
                    && matches!(cmd, CopyPromptInput(_))
                {
                    ctx.copy_text(text);
                }
            }
            Highlight(index) => {
                let selected = self
                    .selected_text()
                    .filter(|s| !s.contains(['\n', '\r']) && s.len() <= 4096);
                if let Some(text) = selected
                    && let Some(session) = active
                        .and_then(|id| self.desk.panes.get_mut(&id))
                        .and_then(|p| p.session.as_mut().ok())
                {
                    session.highlights[index] = text;
                    session.grid.lock().selection = None;
                } else {
                    self.run(ctx, HighlightEditor);
                }
            }
            HighlightEditor => {
                if let Some(s) = self.active() {
                    self.dialog = Some(Dialog::Highlights {
                        serial: s.serial,
                        texts: s.highlights.clone(),
                    });
                }
            }
            Clear | ClearScreen | ClearAll | ResetTerminal | ResetHighlights => {
                if let Some(pane) = active.and_then(|id| self.desk.panes.get_mut(&id))
                    && let Ok(s) = &mut pane.session
                {
                    match cmd {
                        Clear => s.clear_history(),
                        ResetTerminal => s.reset_terminal(),
                        ResetHighlights => s.highlights = Default::default(),
                        _ => s.clear_screen(cmd == ClearAll),
                    }
                }
            }
            SearchOnline(index) => {
                let text = self.selected_text().unwrap_or_default();
                if let Some(engine) = self.cfg.search_engines.get(index)
                    && let Some(url) = engine.query(&text)
                {
                    ctx.open_url(egui::OpenUrl::new_tab(url));
                }
            }
            Zoom(delta) => {
                let mut cfg = self.cfg.clone();
                cfg.font_size = if delta == 0 {
                    cfg.interface.font_base()
                } else {
                    (cfg.font_size + delta as f32).clamp(6., 72.)
                };
                if let Err(e) = self.save(ctx, cfg) {
                    self.notify(e);
                }
            }
        }
        if active != self.desk.active_id() {
            self.find = None;
            self.preedit.clear();
        }
        ctx.request_repaint();
    }

    /// Keep the local shells of this window for the next start.
    fn remember_shells(&self) {
        let Some(path) = &self.path else { return };
        if !self.cfg.interface.restore_shells {
            return;
        }
        let mut next = self.cfg.clone();
        next.interface.last_shells = self
            .desk
            .tabs
            .iter()
            .filter(|tab| tab.group == Group::Main)
            .flat_map(|tab| tab.root.ids())
            .filter_map(|id| match self.desk.panes[&id].target {
                Target::Local(shell, ..) => Some(shell),
                Target::Remote(..) => None,
            })
            .take(crate::Interface::MAX_LAST_SHELLS)
            .collect();
        if next != self.cfg
            && let Err(e) = Settings::create(path).and_then(|()| next.save_changes(path, &self.cfg))
        {
            eprintln!("{}", e.text(self.cfg.language));
        }
    }

    pub(super) fn selected_text(&self) -> Option<String> {
        self.active()?.selected_text()
    }

    pub(super) fn close_tabs(&mut self, ctx: &Context, ids: &[u64]) {
        for &id in ids {
            self.close(ctx, id, true);
        }
    }

    pub(super) fn quit(&mut self, ctx: &Context) {
        self.quitting = true;
        self.remember_shells();
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_shortcuts_leave_control_sequences_for_the_shell() {
        for k in [Key::C, Key::D, Key::K, Key::W, Key::A, Key::T, Key::F] {
            assert_eq!(shortcut(k, Modifiers::CTRL), None);
        }
        assert_eq!(shortcut(Key::Tab, Modifiers::CTRL), Some(Command::Cycle(1)));
        assert_eq!(
            shortcut(Key::D, Modifiers::MAC_CMD),
            Some(Command::Split(Axis::Across))
        );
        assert_eq!(
            shortcut(Key::D, Modifiers::MAC_CMD | Modifiers::SHIFT),
            Some(Command::Split(Axis::Down))
        );
        assert_eq!(
            shortcut(Key::F3, Modifiers::MAC_CMD | Modifiers::SHIFT),
            Some(Command::FindSelection(true))
        );
        assert_eq!(
            shortcut(Key::F3, Modifiers::ALT),
            Some(Command::FindNext(false))
        );
        assert_eq!(
            shortcut(Key::Num1, Modifiers::MAC_CMD),
            Some(Command::Select(0))
        );
        assert_eq!(
            shortcut(Key::Equals, Modifiers::MAC_CMD),
            Some(Command::Zoom(1))
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn control_shift_reaches_every_command_and_alt_selects_the_variant() {
        let base = Modifiers::CTRL | Modifiers::SHIFT;
        for (key, plain, variant) in [
            (Key::B, Command::ToggleSidebar, Command::ToggleBottom),
            (Key::F, Command::Find, Command::FocusMode),
            (Key::W, Command::ClosePane, Command::CloseTab),
            (
                Key::F3,
                Command::FindSelection(false),
                Command::FindSelection(true),
            ),
            (
                Key::D,
                Command::Split(Axis::Across),
                Command::Split(Axis::Down),
            ),
        ] {
            assert_eq!(shortcut(key, base), Some(plain));
            assert_eq!(shortcut(key, base | Modifiers::ALT), Some(variant));
        }
        // Shifted punctuation arrives as its own logical key.
        assert_eq!(
            shortcut(Key::CloseCurlyBracket, base),
            Some(Command::NextPane)
        );
        assert_eq!(
            shortcut(Key::Exclamationmark, base),
            Some(Command::Select(0))
        );
    }

    #[test]
    fn shortcut_labels_match_other_keyboards() {
        for (mac, other) in [
            ("Find    ⌘F", "Find    Ctrl+Shift+F"),
            ("⌘D   /   ⇧⌘D", "Ctrl+Shift+D   /   Ctrl+Shift+Alt+D"),
            ("⇧⌃Tab", "Ctrl+Shift+Tab"),
            ("Meta+Shift+W", "Ctrl+Shift+Alt+W"),
            ("⇧Enter", "Shift+Enter"),
        ] {
            assert_eq!(other_keys(mac), other);
        }
    }

    #[test]
    fn option_letters_stay_with_the_terminal() {
        for key in Key::ALL {
            if key.name().len() == 1 {
                assert_eq!(shortcut(*key, Modifiers::ALT), None, "{}", key.name());
            }
        }
    }

    #[test]
    fn multiline_or_large_pastes_must_be_reviewed() {
        assert!(!review_paste("echo hello"));
        assert!(review_paste("echo hello\n"));
        assert!(review_paste("echo a\recho b"));
        assert!(review_paste(&"a".repeat(4097)));
    }
}
