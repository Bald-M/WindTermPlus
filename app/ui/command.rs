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
    #[cfg(target_os = "macos")]
    ProfilesDirectory,
    EditDefaults,
    Edit(usize),
    DuplicateSaved(usize),
    MoveSaved(usize),
    Delete(usize),
    Saved(usize, Protocol),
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
    Zoom(i8),
    Quit,
}

pub(super) fn shortcut(key: Key, mods: Modifiers) -> Option<Command> {
    use Command::*;
    if key == Key::Tab && mods.ctrl {
        return Some(Cycle(if mods.shift { -1 } else { 1 }));
    }
    if !mods.mac_cmd && (cfg!(target_os = "macos") || !mods.ctrl || !mods.shift) {
        return None;
    }
    Some(match key {
        Key::T => New,
        Key::N => Connect,
        Key::O => Folder,
        Key::B if mods.shift => ToggleBottom,
        Key::B => ToggleSidebar,
        Key::F if mods.shift => FocusMode,
        Key::F => Find,
        Key::Comma => Settings,
        Key::Slash | Key::Questionmark => Help,
        Key::Q => Quit,
        Key::D => Split(if mods.shift { Axis::Down } else { Axis::Across }),
        Key::W => {
            if mods.shift {
                CloseTab
            } else {
                ClosePane
            }
        }
        Key::Enter => Maximize,
        Key::CloseBracket => NextPane,
        Key::Equals | Key::Plus => Zoom(1),
        Key::Minus => Zoom(-1),
        Key::Num0 => Zoom(0),
        Key::Num1 => Select(0),
        Key::Num2 => Select(1),
        Key::Num3 => Select(2),
        Key::Num4 => Select(3),
        Key::Num5 => Select(4),
        Key::Num6 => Select(5),
        Key::Num7 => Select(6),
        Key::Num8 => Select(7),
        Key::Num9 => Select(8),
        Key::L => FocusCommandBar,
        Key::K => Clear,
        Key::A => SelectAll,
        Key::C => Copy,
        Key::V => Paste,
        _ => return None,
    })
}

pub(super) fn review_paste(text: &str) -> bool {
    text.contains(['\r', '\n']) || text.len() > 4096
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
                #[cfg(target_os = "macos")]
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
                #[cfg(not(target_os = "macos"))]
                self.run(ctx, Settings);
            }
            DockShell => {
                self.desk.open_in(
                    local(&self.cfg, self.cfg.shell),
                    &self.cfg,
                    ctx,
                    None,
                    Group::Shell,
                );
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
            ToggleHiddenFiles => {
                let mut next = self.cfg.clone();
                next.interface.hidden_files ^= true;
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
            #[cfg(target_os = "macos")]
            ProfilesDirectory => {
                if let Some(dir) = self.path.as_ref().and_then(|path| path.parent())
                    && !std::process::Command::new("/usr/bin/open")
                        .arg(dir)
                        .status()
                        .is_ok_and(|status| status.success())
                {
                    self.dialog = Some(Dialog::Error(
                        lang.pick(
                            "Could not open the profiles directory in Finder.",
                            "无法在访达中打开配置目录。",
                        )
                        .into(),
                    ));
                }
            }
            Connect | Edit(_) | DuplicateSaved(_) | MoveSaved(_) | EditDefaults => {
                let mut form = dialogs::ConnectionForm::new(&self.cfg);
                let (mode, draft) = match cmd {
                    Edit(i) | MoveSaved(i) | DuplicateSaved(i) => {
                        let Some(server) = self.cfg.servers.get(i) else {
                            return;
                        };
                        if cmd == DuplicateSaved(i) {
                            let mut copy = server.clone();
                            copy.name =
                                format!("{} {}", server.label(), lang.pick("(Copy)", "（副本）"));
                            (SessionEdit::New, copy)
                        } else {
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
                    *pane = Pane::new(
                        pane.target.clone(),
                        &self.cfg,
                        ctx,
                        self.desk.integration.as_deref(),
                    );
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
                self.dialog = Some(Dialog::Preferences {
                    page: Default::default(),
                    draft: self.cfg.clone(),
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
            Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            SelectAll => {
                if let Some(s) = self.active() {
                    s.select_all();
                }
            }
            Clear => {
                if let Some(pane) = active.and_then(|id| self.desk.panes.get_mut(&id))
                    && let Ok(s) = &mut pane.session
                {
                    s.clear_history();
                }
            }
            Zoom(delta) => {
                let mut cfg = self.cfg.clone();
                cfg.font_size = if delta == 0 {
                    crate::settings::Settings::default().font_size
                } else {
                    (cfg.font_size + delta as f32).clamp(10., 32.)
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

    pub(super) fn quit(&mut self, ctx: &Context) {
        self.quitting = true;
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
            shortcut(Key::Num1, Modifiers::MAC_CMD),
            Some(Command::Select(0))
        );
        assert_eq!(
            shortcut(Key::Equals, Modifiers::MAC_CMD),
            Some(Command::Zoom(1))
        );
    }

    #[test]
    fn multiline_or_large_pastes_must_be_reviewed() {
        assert!(!review_paste("echo hello"));
        assert!(review_paste("echo hello\n"));
        assert!(review_paste("echo a\recho b"));
        assert!(review_paste(&"a".repeat(4097)));
    }
}
