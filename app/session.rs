pub(crate) mod lines;
use crate::connection::Launch;
use crate::settings::{Cursor, Settings};
use alacritty_terminal::{
    Term,
    event::{Event, EventListener, WindowSize},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Boundary, Column, Direction, Line, Point, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config, Osc52, TermMode, search::RegexSearch},
    tty,
    vte::ansi::{CursorShape, CursorStyle, Rgb},
};
use eframe::egui;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Instant,
};

pub fn size(cols: u16, rows: u16) -> WindowSize {
    WindowSize {
        num_cols: cols,
        num_lines: rows,
        cell_width: 8,
        cell_height: 18,
    }
}

#[derive(Clone)]
pub struct Listener {
    ctx: egui::Context,
    events: SyncSender<Event>,
    closed: Arc<AtomicBool>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => (),
            Event::Exit => self.closed.store(true, Ordering::Release),
            Event::MouseCursorDirty | Event::ClipboardLoad(..) | Event::ClipboardStore(..) => {
                return;
            }
            // The parser runs under the grid lock. Never wait on a busy UI here.
            other => {
                let _ = self.events.try_send(other);
            }
        }
        self.ctx.request_repaint();
    }
}

pub type Grid = Term<Listener>;

pub struct Session {
    pub grid: Arc<FairMutex<Grid>>,
    tx: EventLoopSender,
    events: Receiver<Event>,
    closed: Arc<AtomicBool>,
    pub title: String,
    pub size: WindowSize,
    pub status: Option<String>,
    pub bell: Option<Instant>,
    pub lines: lines::Lines,
}

fn config(settings: &Settings) -> Config {
    let shape = match settings.cursor {
        Cursor::Bar => CursorShape::Beam,
        Cursor::Block => CursorShape::Block,
        Cursor::Underline => CursorShape::Underline,
    };
    Config {
        scrolling_history: settings.scrollback,
        default_cursor_style: CursorStyle {
            shape,
            blinking: settings.blink,
        },
        osc52: Osc52::Disabled,
        ..Config::default()
    }
}

struct Viewport(WindowSize);
impl Dimensions for Viewport {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }
    fn screen_lines(&self) -> usize {
        self.0.num_lines as usize
    }
    fn columns(&self) -> usize {
        self.0.num_cols as usize
    }
}

impl Session {
    pub fn spawn(
        cmd: Launch,
        dim: WindowSize,
        settings: &Settings,
        ctx: &egui::Context,
    ) -> Result<Self, String> {
        let mut options = tty::Options {
            shell: Some(tty::Shell::new(cmd.program, cmd.args)),
            working_directory: Some(cmd.cwd),
            drain_on_exit: true,
            ..Default::default()
        };
        for (k, v) in [
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "WindTermPlus"),
            ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
        ] {
            options.env.insert(k.into(), v.into());
        }
        if std::env::var_os("LANG").is_none() {
            options.env.insert("LANG".into(), "en_US.UTF-8".into());
        }
        // Darwin lacks the Linux C.UTF-8 locale. Readline falls back to 7-bit input
        // if a parent process (e.g. an IDE) exports this unsupported locale.
        #[cfg(target_os = "macos")]
        for key in ["LANG", "LC_CTYPE", "LC_ALL"] {
            if let Ok(value) = std::env::var(key)
                && matches!(value.to_ascii_lowercase().as_str(), "c.utf-8" | "c.utf8")
            {
                options.env.insert(key.into(), "en_US.UTF-8".into());
            }
        }
        let (sender, events) = mpsc::sync_channel(256);
        let closed = Arc::new(AtomicBool::new(false));
        let listener = Listener {
            ctx: ctx.clone(),
            events: sender,
            closed: closed.clone(),
        };
        let grid = Arc::new(FairMutex::new(Term::new(
            config(settings),
            &Viewport(dim),
            listener.clone(),
        )));
        let pty = tty::new(&options, dim, 0).map_err(|e| format!("无法启动会话 · {e}"))?;
        let io =
            EventLoop::new(grid.clone(), listener, pty, true, false).map_err(|e| e.to_string())?;
        let tx = io.channel();
        // Detach the reader so a slow child cannot block the window when a pane closes.
        drop(io.spawn());
        Ok(Self {
            grid,
            tx,
            events,
            closed,
            size: dim,
            title: String::new(),
            status: None,
            bell: None,
            lines: Default::default(),
        })
    }

    pub fn poll(&mut self, color: impl Fn(usize) -> Rgb) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::PtyWrite(text) => self.write(text.into_bytes()),
                Event::ColorRequest(index, answer) => self.write(answer(color(index)).into_bytes()),
                Event::TextAreaSizeRequest(answer) => self.write(answer(self.size).into_bytes()),
                Event::Bell => self.bell = Some(Instant::now()),
                Event::Title(s) => {
                    self.title = s.chars().filter(|c| !c.is_control()).take(140).collect()
                }
                Event::ResetTitle => self.title.clear(),
                Event::ChildExit(s) => {
                    self.status = Some(match s.code() {
                        Some(0) => "会话已结束".into(),
                        Some(code) => format!("进程已退出 · 状态码 {code}"),
                        None => "进程已终止".into(),
                    });
                }
                _ => (),
            }
        }
        if self.exited() && self.status.is_none() {
            self.status = Some("会话已结束".into());
        }
    }

    pub fn exited(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    // Stop the PTY but retain its grid so the user can still copy the scrollback.
    pub fn disconnect(&mut self) {
        self.closed.store(true, Ordering::Release);
        self.status = Some("会话已断开".into());
        let _ = self.tx.send(Msg::Shutdown);
    }

    pub fn reconfigure(&self, settings: &Settings) {
        self.grid.lock().set_options(config(settings));
    }

    pub fn resize(&mut self, size: WindowSize) {
        let s = self.size;
        if (s.num_cols, s.num_lines, s.cell_width, s.cell_height)
            == (
                size.num_cols,
                size.num_lines,
                size.cell_width,
                size.cell_height,
            )
        {
            return;
        }
        self.size = size;
        self.grid.lock().resize(Viewport(size));
        let _ = self.tx.send(Msg::Resize(size));
    }

    pub fn write(&self, bytes: Vec<u8>) {
        self.enqueue(bytes);
    }

    fn enqueue(&self, bytes: Vec<u8>) -> bool {
        if bytes.is_empty() {
            return false;
        }
        if self.tx.send(Msg::Input(bytes.into())).is_err() {
            self.closed.store(true, Ordering::Release);
            return false;
        }
        true
    }

    pub fn input(&self, bytes: Vec<u8>) -> bool {
        if self.exited() || bytes.is_empty() {
            return false;
        }
        {
            let mut t = self.grid.lock();
            t.scroll_display(Scroll::Bottom);
            t.selection = None;
        }
        self.enqueue(bytes)
    }

    pub fn mode(&self) -> TermMode {
        *self.grid.lock().mode()
    }

    pub fn paste(&self, text: &str) {
        self.input(paste_bytes(text, self.mode()));
    }

    pub fn send_command(&self, text: &str) -> bool {
        let mode = self.mode();
        let mut bytes = paste_bytes(text, mode);
        // Send Enter outside bracketed paste, in the same PTY message. Plain paste
        // already submits a trailing line break, so don't generate an extra one.
        if !bytes.ends_with(b"\r") {
            bytes.extend(crate::input::key(
                egui::Key::Enter,
                egui::Modifiers::NONE,
                mode,
            ));
        }
        self.input(bytes)
    }

    pub fn scroll_to(&self, line: Line) {
        let mut term = self.grid.lock();
        let line = line.clamp(term.topmost_line(), term.bottommost_line());
        term.scroll_to_point(Point::new(line, Column(0)));
    }

    pub fn copy(&self) -> Option<String> {
        self.grid.lock().selection_to_string()
    }

    pub fn select_all(&self) {
        let mut t = self.grid.lock();
        let mut sel = Selection::new(
            SelectionType::Simple,
            Point::new(t.topmost_line(), Column(0)),
            Side::Left,
        );
        sel.update(
            Point::new(t.bottommost_line(), t.last_column()),
            Side::Right,
        );
        t.selection = Some(sel);
    }

    #[cfg(test)]
    pub fn find(&self, text: &str, backwards: bool, next: bool) -> bool {
        self.find_pattern(&regex::escape(text), backwards, next)
    }

    pub fn match_count(&self, pattern: &str) -> usize {
        use alacritty_terminal::term::search::RegexIter;
        let Ok(mut re) = RegexSearch::new(pattern) else {
            return 0;
        };
        let term = self.grid.lock();
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        RegexIter::new(start, end, Direction::Right, &term, &mut re).count()
    }

    pub fn find_pattern(&self, text: &str, backwards: bool, next: bool) -> bool {
        let mut t = self.grid.lock();
        let range = t.selection.as_ref().and_then(|s| s.to_range(&*t));
        t.selection = None;
        if text.is_empty() {
            return false;
        }
        let Ok(mut re) = RegexSearch::new(text) else {
            return false;
        };
        let dir = if backwards {
            Direction::Left
        } else {
            Direction::Right
        };
        let first = Point::new(t.topmost_line(), Column(0));
        let last = Point::new(t.bottommost_line(), t.last_column());
        let origin = match (next, range, backwards) {
            (true, Some(r), true) if r.start > first => r.start.sub(&*t, Boundary::Grid, 1),
            (true, Some(r), false) if r.end < last => r.end.add(&*t, Boundary::Grid, 1),
            (_, _, true) => last,
            _ => first,
        };
        let Some(hit) = t.search_next(&mut re, origin, dir, dir.opposite(), None) else {
            return false;
        };
        let mut sel = Selection::new(SelectionType::Simple, *hit.start(), Side::Left);
        sel.update(*hit.end(), Side::Right);
        t.selection = Some(sel);
        t.scroll_to_point(*hit.start());
        true
    }

    #[cfg(test)]
    fn update_test(&mut self) {
        self.poll(|_| Rgb { r: 0, g: 0, b: 0 });
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let t = self.grid.lock();
        t.bounds_to_string(
            Point::new(t.topmost_line(), Column(0)),
            Point::new(t.bottommost_line(), t.last_column()),
        )
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Shutdown);
    }
}

pub fn paste_bytes(text: &str, mode: TermMode) -> Vec<u8> {
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        .collect();
    if mode.contains(TermMode::BRACKETED_PASTE) {
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        clean.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, target_os = "macos"))]
mod openssh_tests;
