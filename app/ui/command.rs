use super::*;
use egui::{Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    New,
    NewShell(Shell),
    Folder,
    Connect,
    Edit(usize),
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
        Key::B => ToggleSidebar,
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
        use Command::*;
        let active = self.desk.active_id();
        match cmd {
            New => self.open(ctx, local(&self.cfg, self.cfg.shell), None),
            NewShell(shell) => self.open(ctx, local(&self.cfg, shell), None),
            Folder => {
                #[cfg(target_os = "macos")]
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("选择终端的工作目录")
                    .pick_folder()
                {
                    self.open(ctx, Target::Local(self.cfg.shell, dir), None);
                }
                #[cfg(not(target_os = "macos"))]
                self.run(ctx, Settings);
            }
            ToggleSidebar => self.sidebar = Some(!self.sidebar_visible(ctx)),
            Connect | Edit(_) => {
                let index = if let Edit(i) = cmd { Some(i) } else { None };
                let draft = index
                    .and_then(|i| self.cfg.servers.get(i))
                    .cloned()
                    .unwrap_or_default();
                self.dialog = Some(Dialog::Server {
                    index,
                    draft,
                    error: String::new(),
                    focus: true,
                });
            }
            Saved(index, protocol) => {
                if let Some(server) = self.cfg.servers.get(index) {
                    self.open(ctx, Target::Remote(protocol, server.clone()), None);
                }
            }
            Sftp => {
                if let Some(Target::Remote(_, server)) = self.desk.active().map(|p| &p.target) {
                    self.open(ctx, Target::Remote(Protocol::Sftp, server.clone()), None);
                }
            }
            Upload => self.transfer(Direction::Upload, None),
            Download => self.transfer(Direction::Download, None),
            Focus(id) => {
                self.desk.focus(id);
                self.reveal_tab = true;
            }
            Select(idx) => {
                if idx < self.desk.tabs.len() {
                    self.desk.selected = idx;
                    self.reveal_tab = true;
                }
            }
            Cycle(dir) => {
                let len = self.desk.tabs.len();
                if len > 0 {
                    self.run(
                        ctx,
                        Select(
                            (self.desk.selected as isize + dir).rem_euclid(len as isize) as usize
                        ),
                    );
                }
            }
            NextPane => self.desk.cycle_pane(1),
            Maximize => {
                if let Some(tab) = self.desk.tabs.get_mut(self.desk.selected)
                    && matches!(tab.root, Node::Split { .. })
                {
                    tab.maximized = !tab.maximized;
                }
            }
            Duplicate(id) => {
                if let Some(pane) = self.desk.panes.get(&id) {
                    self.open(ctx, pane.target.clone(), None);
                }
            }
            Reconnect(id) => {
                if let Some(pane) = self.desk.panes.get_mut(&id)
                    && !pane.live()
                {
                    *pane = Pane::new(pane.target.clone(), &self.cfg, ctx);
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
                if live {
                    self.dialog = Some(Dialog::ConfirmClose(Some((id, whole))));
                } else {
                    self.desk.close(id, whole);
                    self.reveal_tab = true;
                    self.find = None;
                }
            }
            Rename(id) => {
                if let Some(tab) = self.desk.tabs.iter().find(|t| t.active == id) {
                    self.dialog = Some(Dialog::Rename {
                        id,
                        name: tab.custom_title.clone(),
                        focus: true,
                    });
                }
            }
            Quit => {
                if self.desk.panes.values().any(Pane::live) {
                    self.dialog = Some(Dialog::ConfirmClose(None));
                } else {
                    self.quit(ctx);
                }
            }
            Help => self.dialog = Some(Dialog::Help),
            Settings => {
                self.dialog = Some(Dialog::Preferences {
                    draft: self.cfg.clone(),
                    error: String::new(),
                })
            }
            Find => {
                if self.active().is_some() {
                    self.find.get_or_insert_with(Search::default).focus = true;
                }
            }
            Copy => {
                if let Some(text) = self
                    .active()
                    .and_then(Session::copy)
                    .filter(|s| !s.is_empty())
                {
                    ctx.copy_text(text);
                    self.notify("已复制选中内容");
                }
            }
            Paste => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
            SelectAll => {
                if let Some(s) = self.active() {
                    s.select_all();
                }
            }
            Clear => {
                if let Some(s) = self.active()
                    && !s.mode().contains(TermMode::ALT_SCREEN)
                {
                    s.grid.lock().grid_mut().clear_history();
                    s.input(vec![12]);
                }
            }
            Zoom(delta) => {
                let mut cfg = self.cfg.clone();
                cfg.font_size = if delta == 0 {
                    15.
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
