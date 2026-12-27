mod chrome;
mod command;
mod dialogs;
#[cfg(target_os = "macos")]
mod menu;
mod panes;
mod screen;
mod theme;
mod widgets;

use crate::{
    connection::{Protocol, Server, Shell, Target},
    input,
    layout::{Axis, Node},
    session::Session,
    settings::Settings,
    transfer::{Direction, Transfer},
    workspace::{Pane, Workspace, local},
};
use alacritty_terminal::{grid::Scroll, term::TermMode};
use command::Command;
use eframe::egui::{self, Context, Event, ImeEvent, Key, ViewportCommand};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use theme::Palette;

enum Dialog {
    Server {
        index: Option<usize>,
        draft: Server,
        error: String,
        focus: bool,
    },
    Preferences {
        draft: Settings,
        error: String,
    },
    Rename {
        id: u64,
        name: String,
        focus: bool,
    },
    Paste {
        id: u64,
        text: String,
    },
    Transfer {
        id: u64,
        draft: Transfer,
        error: String,
    },
    Delete(usize),
    ConfirmClose(Option<(u64, bool)>),
    Help,
    Error(String),
}

#[derive(Default)]
struct Search {
    query: String,
    miss: bool,
    focus: bool,
}

pub struct TerminalApp {
    desk: Workspace,
    cfg: Settings,
    path: Option<PathBuf>,
    sidebar: Option<bool>,
    find: Option<Search>,
    dialog: Option<Dialog>,
    notice: Option<(String, Instant)>,
    preedit: String,
    blink_start: Instant,
    last_focus: Option<u64>,
    reveal_tab: bool,
    quitting: bool,
    #[cfg(target_os = "macos")]
    menu: Option<menu::Native>,
}

impl TerminalApp {
    pub fn new(ctx: &Context) -> Self {
        let path = Settings::path();
        let saved = path
            .as_ref()
            .map(|p| Settings::read(p))
            .unwrap_or_else(|| Err("无法确定配置目录".into()));
        let mut app = match saved {
            Ok(cfg) => Self::start(ctx, cfg, path),
            Err(e) => {
                let mut app = Self::start(ctx, Settings::default(), None);
                app.dialog = Some(Dialog::Error(format!(
                    "{e}\n本次使用默认设置，原文件将保留。"
                )));
                app
            }
        };
        #[cfg(target_os = "macos")]
        match menu::Native::new(ctx) {
            Ok(menu) => app.menu = Some(menu),
            Err(e) => app.notify(format!("无法初始化系统菜单 · {e}")),
        }
        app
    }

    pub fn start(ctx: &Context, cfg: Settings, path: Option<PathBuf>) -> Self {
        theme::setup(ctx, cfg.theme);
        let mut desk = Workspace::default();
        desk.open(local(&cfg, cfg.shell), &cfg, ctx, None);
        Self {
            desk,
            cfg,
            path,
            sidebar: None,
            dialog: None,
            find: None,
            notice: None,
            preedit: String::new(),
            blink_start: Instant::now(),
            last_focus: None,
            reveal_tab: true,
            quitting: false,
            #[cfg(target_os = "macos")]
            menu: None,
        }
    }

    fn sidebar_visible(&self, ctx: &Context) -> bool {
        self.sidebar
            .unwrap_or_else(|| ctx.content_rect().width() >= 840.)
    }

    fn notify(&mut self, message: impl Into<String>) {
        self.notice = Some((message.into(), Instant::now()));
    }

    fn save(&mut self, ctx: &Context, next: Settings) -> Result<(), String> {
        if let Some(path) = &self.path {
            next.save(path)?;
        } else {
            self.notify("本次更改仅在当前窗口生效");
        }
        if self.cfg.theme != next.theme {
            theme::apply(ctx, next.theme);
        }
        if (self.cfg.scrollback, self.cfg.cursor, self.cfg.blink)
            != (next.scrollback, next.cursor, next.blink)
        {
            for pane in self.desk.panes.values() {
                if let Ok(session) = &pane.session {
                    session.reconfigure(&next);
                }
            }
        }
        self.cfg = next;
        Ok(())
    }

    fn open(&mut self, ctx: &Context, target: Target, axis: Option<Axis>) {
        self.desk.open(target, &self.cfg, ctx, axis);
        self.reveal_tab = true;
        self.find = None;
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
        }
    }

    fn paste(&mut self, text: String) {
        if let Some(id) = self.desk.active_id()
            && self.desk.panes[&id].live()
        {
            if command::review_paste(&text) {
                self.dialog = Some(Dialog::Paste { id, text });
            } else if let Some(session) = self.active() {
                session.paste(&text);
            }
        }
    }

    fn insert_paths(&mut self, paths: Vec<PathBuf>) {
        let Some(pane) = self.desk.active() else {
            return;
        };
        let sftp = match pane.target {
            Target::Local(..) => false,
            Target::Remote(Protocol::Sftp, _) => true,
            Target::Remote(Protocol::Ssh, _) => {
                self.notify("请先打开 SFTP 会话再上传文件");
                return;
            }
        };
        if sftp {
            if paths.len() != 1 {
                self.notify("SFTP 每次请选择一个文件");
                return;
            }
            let Some(path) = paths[0].to_str() else {
                self.notify("路径不是有效的 UTF-8");
                return;
            };
            self.transfer(Direction::Upload, Some(path.into()));
            return;
        }
        let mut args = Vec::new();
        for path in paths {
            let Some(text) = path.to_str() else {
                self.notify("路径不是有效的 UTF-8");
                return;
            };
            match input::file_arg(text, false) {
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
        let Some(id) = self.desk.active_id() else {
            return;
        };
        let pane = &self.desk.panes[&id];
        if !pane.live() || !matches!(pane.target, Target::Remote(Protocol::Sftp, _)) {
            self.notify("请先打开 SFTP 会话");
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

    fn keyboard(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if self.dialog.is_some() || egui::Popup::is_any_open(ctx) {
            return;
        }
        if let Some(search) = &mut self.find {
            if raw.events.iter().any(|e|matches!(e,Event::Key{key:Key::F,pressed:true,modifiers,..} if modifiers.mac_cmd)){
                search.focus=true;
            }
            return;
        }
        let mut consume = false;
        raw.events.retain(|event| {
            if !consume {
                match event {
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if let Some(command) = command::shortcut(*key, *modifiers) {
                            self.run(ctx, command);
                            consume = self.dialog.is_some() || self.find.is_some();
                        } else if let Some(s) = self.active() {
                            let scroll = match (*key, modifiers.shift) {
                                (Key::PageUp, true) => Some(Scroll::PageUp),
                                (Key::PageDown, true) => Some(Scroll::PageDown),
                                (Key::Home, true) => Some(Scroll::Top),
                                (Key::End, true) => Some(Scroll::Bottom),
                                _ => None,
                            };
                            if let Some(dir) = scroll {
                                s.grid.lock().scroll_display(dir);
                            } else if self.preedit.is_empty() {
                                self.input(input::key(*key, *modifiers, s.mode()));
                            }
                        }
                    }
                    Event::Text(text) if self.preedit.is_empty() => {
                        self.input(text.as_bytes().to_vec())
                    }
                    Event::Ime(ImeEvent::Preedit(text)) => self.preedit.clone_from(text),
                    Event::Ime(ImeEvent::Commit(text)) => {
                        self.preedit.clear();
                        self.input(text.as_bytes().to_vec());
                    }
                    Event::Ime(ImeEvent::Disabled) => self.preedit.clear(),
                    Event::Copy | Event::Cut => self.run(ctx, Command::Copy),
                    Event::Paste(text) => {
                        self.paste(text.clone());
                        consume = self.dialog.is_some();
                    }
                    _ => (),
                }
            }
            !matches!(
                event,
                Event::Key { .. }
                    | Event::Text(_)
                    | Event::Ime(_)
                    | Event::Copy
                    | Event::Cut
                    | Event::Paste(_)
            )
        });
        if !consume && !raw.dropped_files.is_empty() {
            self.insert_paths(
                raw.dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect(),
            );
        }
    }

    fn update_focus(&mut self, ctx: &Context) {
        let focused = ctx.input(|i| i.focused)
            && self.dialog.is_none()
            && self.find.is_none()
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
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        self.keyboard(ctx, raw);
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.run(ctx, Command::Quit);
        }
        #[cfg(target_os = "macos")]
        while let Some(command) = self.menu.as_ref().and_then(|menu| menu.next()) {
            if self.dialog.is_none() || command == Command::Quit {
                self.run(ctx, command);
            }
        }
        let p = Palette::new(ctx.style().visuals.dark_mode);
        for pane in self.desk.panes.values_mut() {
            if let Ok(s) = &mut pane.session {
                s.poll(|n| p.rgb(n));
            }
        }
        self.update_focus(ctx);
        let mut pending = None;
        self.chrome(ctx, p, &mut pending);
        self.panes(ctx, p, &mut pending);
        if let Some(cmd) = pending {
            self.run(ctx, cmd);
        }
        self.dialogs(ctx, p);
        self.notice(ctx, p);
    }
}
#[cfg(test)]
mod tests;
