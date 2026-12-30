pub(crate) mod integration;
pub(crate) mod lines;
pub(crate) mod log;
pub(crate) mod login;
mod marks;
mod prompt;
pub(crate) use prompt::{Console, Input};
pub(crate) const TERM: &str = "xterm-256color";
/// Whether a bell is audible as well as visible.
pub(crate) const BEEPS: bool = cfg!(target_os = "macos");
use crate::connection::Launch;
#[cfg(unix)]
use crate::connection::Protocol;
use crate::language::UiError;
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
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::Instant,
};

/// The language setting a local shell starts with.
pub(crate) fn locale() -> String {
    std::env::var("LANG")
        .ok()
        .filter(|name| {
            !cfg!(target_os = "macos")
                || !matches!(name.to_ascii_lowercase().as_str(), "c.utf-8" | "c.utf8")
        })
        .unwrap_or_else(|| "en_US.UTF-8".into())
}

fn beep() {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        #[link(name = "AppKit", kind = "framework")]
        unsafe extern "C" {
            safe fn NSBeep();
        }
        NSBeep();
    }
}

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
    output: Arc<AtomicBool>,
    // The exit code must not compete with bursts of title and bell events.
    code: Arc<OnceLock<Option<i32>>>,
    marks: Arc<Mutex<marks::State>>,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => self.output.store(true, Ordering::Release),
            Event::ChildExit(status) => {
                let _ = self.code.set(status.code());
            }
            Event::Exit => self.closed.store(true, Ordering::Release),
            Event::MouseCursorDirty | Event::ClipboardLoad(..) | Event::ClipboardStore(..) => {
                return;
            }
            Event::PtyWrite(text) if self.marks.lock().unwrap().answer(&text) => (),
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
    log_errors: Option<Receiver<UiError>>,
    closed: Arc<AtomicBool>,
    output: Arc<AtomicBool>,
    code: Arc<OnceLock<Option<i32>>>,
    pub title: String,
    pub size: WindowSize,
    status: Option<End>,
    pub bell: Option<Instant>,
    pub profile: crate::TerminalOptions,
    pub lines: lines::Lines,
    pub highlights: [String; 7],
    pub monitor: Option<Box<crate::monitor::Monitor>>,
    /// Never reused, so late results cannot reach a reconnected pane.
    pub serial: u64,
    pub started: Instant,
    /// Where the cursor was last painted, for overlays next to it.
    pub caret: egui::Rect,
    /// How many times input was sent, whoever sent it.
    pub inputs: std::cell::Cell<u64>,
    /// Clearing the history removed the start of the line that is now the first.
    cut: bool,
    marks: Arc<Mutex<marks::State>>,
    foreground: Option<prompt::Foreground>,
    /// The terminal device of an SSH client.
    #[cfg(unix)]
    remote_tty: Option<std::fs::File>,
    login: Option<login::Login>,
}

fn cursor_shape(cursor: Cursor) -> CursorShape {
    match cursor {
        Cursor::Bar => CursorShape::Beam,
        Cursor::Block => CursorShape::Block,
        Cursor::Rectangle => CursorShape::HollowBlock,
        Cursor::Underline => CursorShape::Underline,
    }
}

fn config(settings: &Settings, profile: &crate::TerminalOptions) -> Config {
    let shape = cursor_shape(profile.cursor.unwrap_or(settings.cursor));
    let punctuation = profile
        .separators
        .as_deref()
        .unwrap_or(crate::TerminalOptions::WORD_SEPARATORS);
    Config {
        semantic_escape_chars: format!(" \t{punctuation}"),
        scrolling_history: profile
            .scrollback
            .map_or(settings.scrollback, |n| n.clamp(100, 100_000)),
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

#[derive(Clone, Copy)]
enum End {
    Exit(Option<i32>),
    Disconnected,
}

static SERIAL: AtomicU64 = AtomicU64::new(1);

impl Session {
    pub fn status(&self, lang: crate::Language) -> Option<String> {
        Some(match self.status? {
            End::Exit(Some(0)) => lang.pick("Session ended", "会话已结束").into(),
            End::Exit(Some(code)) => crate::language::local_format!(
                lang,
                "Process exited with status {code}",
                "进程已退出 · 状态码 {code}"
            ),
            End::Exit(None) => lang.pick("Process terminated", "进程已终止").into(),
            End::Disconnected => lang.pick("Session disconnected", "会话已断开").into(),
        })
    }

    #[cfg(test)]
    pub fn spawn(
        cmd: Launch,
        dim: WindowSize,
        settings: &Settings,
        ctx: &egui::Context,
    ) -> Result<Self, UiError> {
        Self::spawn_named(
            cmd,
            dim,
            settings,
            ctx,
            "session",
            &mut log::Writers::default(),
        )
    }

    pub(crate) fn take_log_error(&self) -> Option<UiError> {
        self.log_errors.as_ref()?.try_recv().ok()
    }

    pub fn spawn_named(
        cmd: Launch,
        dim: WindowSize,
        settings: &Settings,
        ctx: &egui::Context,
        name: &str,
        writers: &mut log::Writers,
    ) -> Result<Self, UiError> {
        let (log, log_errors) = writers.start(&cmd.profile.logging, name, ctx)?.unzip();
        let mut cmd = cmd;
        let monitor = crate::monitor::Monitor::prepare(&mut cmd);
        #[cfg(unix)]
        let remote = [Protocol::Ssh, Protocol::Sftp]
            .iter()
            .any(|p| p.program() == cmd.program);
        // The Windows backend escapes arguments but not the program path.
        #[cfg(windows)]
        let cmd = Launch {
            program: format!("\"{}\"", cmd.program),
            ..cmd
        };
        let mut options = tty::Options {
            #[cfg(windows)]
            escape_args: true,
            shell: Some(tty::Shell::new(cmd.program, cmd.args)),
            working_directory: Some(cmd.cwd),
            drain_on_exit: true,
            ..Default::default()
        };
        for (k, v) in [
            ("TERM", TERM),
            ("COLORTERM", "truecolor"),
            ("TERM_PROGRAM", "WindTermPlus"),
            ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
        ] {
            options.env.insert(k.into(), v.into());
        }
        options.env.extend(cmd.env);
        if std::env::var_os("LANG").is_none() {
            options.env.insert("LANG".into(), locale());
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
        let code = Arc::new(OnceLock::new());
        let marks = Arc::new(Mutex::new(marks::State::default()));
        let output = Arc::new(AtomicBool::new(false));
        let listener = Listener {
            marks: marks.clone(),
            ctx: ctx.clone(),
            events: sender,
            closed: closed.clone(),
            output: output.clone(),
            code: code.clone(),
        };
        let mut grid = Term::new(
            config(settings, &cmd.profile),
            &Viewport(dim),
            listener.clone(),
        );
        // A child may emit mode changes as soon as the PTY reader starts.
        Self::initial_modes(&mut grid, &cmd.profile);
        let grid = Arc::new(FairMutex::new(grid));
        let failed = |e| UiError::new("Failed to start the session", "无法启动会话").with_detail(e);
        let pty = tty::new(&options, dim, 0).map_err(failed)?;
        #[cfg(windows)]
        let foreground = None;
        #[cfg(unix)]
        let foreground = if remote {
            None
        } else {
            Some(prompt::Foreground {
                tty: pty.file().try_clone().map_err(failed)?,
                pid: pty.child().id() as i32,
            })
        };
        #[cfg(unix)]
        let remote_tty = remote
            .then(|| pty.file().try_clone())
            .transpose()
            .map_err(failed)?;
        let pty = marks::Tapped::new(pty, marks.clone(), log);
        let io = EventLoop::new(grid.clone(), listener, pty, true, false).map_err(|e| {
            UiError::new(
                "Failed to start the terminal reader",
                "无法启动终端读取线程",
            )
            .with_detail(e)
        })?;
        let tx = io.channel();
        // Detach the reader so a slow child cannot block the window when a pane closes.
        drop(io.spawn());
        Ok(Self {
            grid,
            tx,
            events,
            log_errors,
            closed,
            output,
            code,
            size: dim,
            title: String::new(),
            status: None,
            bell: None,
            profile: cmd.profile,
            lines: Default::default(),
            highlights: Default::default(),
            monitor,
            serial: SERIAL.fetch_add(1, Ordering::Relaxed),
            started: Instant::now(),
            caret: egui::Rect::NOTHING,
            inputs: Default::default(),
            cut: false,
            marks,
            foreground,
            #[cfg(unix)]
            remote_tty,
            login: None,
        })
    }

    /// Whether anything was printed since the last call.
    pub fn take_output(&self) -> bool {
        self.output.swap(false, Ordering::AcqRel)
    }

    pub fn poll(&mut self, color: impl Fn(usize) -> Rgb) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::PtyWrite(text) => self.write(text.into_bytes()),
                Event::ColorRequest(index, answer) => self.write(answer(color(index)).into_bytes()),
                Event::TextAreaSizeRequest(answer) => self.write(answer(self.size).into_bytes()),
                Event::Bell
                    if !self.profile.mute
                        && self.bell.is_none_or(|last| {
                            last.elapsed().as_secs() >= u64::from(self.profile.bell_interval)
                        }) =>
                {
                    self.bell = Some(Instant::now());
                    beep();
                }
                Event::Title(s) => {
                    self.title = s.chars().filter(|c| !c.is_control()).take(140).collect()
                }
                Event::ResetTitle => self.title.clear(),
                _ => (),
            }
        }
        self.answer_login();
        if self.exited() && self.status.is_none() {
            self.status = Some(End::Exit(self.code.get().copied().unwrap_or(Some(0))));
        }
    }

    pub fn exited(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    // Stop the PTY but retain its grid so the user can still copy the scrollback.
    pub fn disconnect(&mut self) {
        self.closed.store(true, Ordering::Release);
        self.status = Some(End::Disconnected);
        let _ = self.tx.send(Msg::Shutdown);
    }

    fn initial_modes(grid: &mut Grid, profile: &crate::TerminalOptions) {
        use alacritty_terminal::vte::ansi::{
            Handler, Mode, NamedMode, NamedPrivateMode, PrivateMode,
        };
        if !profile.wrap {
            grid.unset_private_mode(PrivateMode::Named(NamedPrivateMode::LineWrap));
        }
        if profile.new_line {
            grid.set_mode(Mode::Named(NamedMode::LineFeedNewLine));
        }
        if profile.cursor_keys {
            grid.set_private_mode(PrivateMode::Named(NamedPrivateMode::CursorKeys));
        }
    }

    pub fn reconfigure(&self, settings: &Settings) {
        self.grid
            .lock()
            .set_options(config(settings, &self.profile));
    }

    pub fn key(&self, key: egui::Key, mods: egui::Modifiers) -> Vec<u8> {
        use crate::KeyAction;
        if mods.is_none() {
            let map = match key {
                egui::Key::Backspace => self.profile.backspace,
                egui::Key::Delete => self.profile.delete,
                _ => KeyAction::Automatic,
            };
            match map {
                KeyAction::Backspace => return vec![8],
                KeyAction::Delete => return vec![127],
                KeyAction::Automatic => (),
            }
        }
        crate::input::key(key, mods, self.mode())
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
        // Reflow moves the prompt to a row that nobody reported.
        if let Some((row, _)) = &mut self.marks.lock().unwrap().column {
            *row = usize::MAX;
        }
        let _ = self.tx.send(Msg::Resize(size));
    }

    /// Behave like an SSH client, which says nothing about the far end.
    #[cfg(test)]
    pub(crate) fn forget_shell(&mut self) {
        self.foreground = None;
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
            // Enter and Ctrl+C end the line, and so does Ctrl+D on an empty one.
            // Its prompt marks no longer apply.
            let ended = bytes.iter().any(|b| matches!(b, b'\r' | b'\n' | 3))
                || (bytes.contains(&4)
                    && matches!(self.console(), Console::Line(i) if i.text.is_empty()));
            let mut t = self.grid.lock();
            t.scroll_display(Scroll::Bottom);
            t.selection = None;
            if ended {
                self.marks.lock().unwrap().submitted();
            }
        }
        self.inputs.set(self.inputs.get() + 1);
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

    /// Lines and characters in the buffer, up to the cursor.
    pub fn buffer_size(&self) -> (usize, usize) {
        use alacritty_terminal::term::cell::LineLength;
        let term = self.grid.lock();
        let grid = term.grid();
        let cursor = grid.cursor.point;
        let (first, last) = (term.topmost_line().0, cursor.line.0);
        let chars = (first..=last)
            .map(|line| {
                let used = grid[Line(line)].line_length().0;
                if line == last {
                    used.max(cursor.column.0)
                } else {
                    used
                }
            })
            .sum();
        ((last - first + 1) as usize, chars)
    }

    /// Bring the previous or next command of the outline to the top.
    pub fn step_command(&self, forward: bool) {
        let commands = self.commands();
        let mut term = self.grid.lock();
        let offset = term.grid().display_offset() as i32;
        let mut lines = commands.into_iter().map(|(line, _)| line.0);
        let target = if forward {
            lines.find(|line| *line > -offset)
        } else {
            lines.rev().find(|line| *line < -offset)
        };
        if let Some(line) = target {
            term.scroll_display(Scroll::Delta(-line.min(0) - offset));
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        self.copy().filter(|text| !text.is_empty())
    }

    pub fn copy(&self) -> Option<String> {
        self.grid.lock().selection_to_string()
    }

    pub fn clear_history(&mut self) {
        let mut t = self.grid.lock();
        if !t.mode().contains(TermMode::ALT_SCREEN) {
            t.scroll_display(Scroll::Bottom);
            t.selection = None;
            self.lines.drop_history(t.history_size());
            if t.history_size() > 0 {
                self.cut = lines::wraps(&t.grid()[Line(-1)][..]);
            }
            t.grid_mut().clear_history();
        }
    }

    pub fn clear_screen(&mut self, all: bool) {
        use alacritty_terminal::vte::ansi::{ClearMode, Handler};
        let mut term = self.grid.lock();
        term.scroll_display(Scroll::Bottom);
        term.clear_screen(ClearMode::All);
        term.goto(0, 0);
        if all && !term.mode().contains(TermMode::ALT_SCREEN) {
            term.grid_mut().clear_history();
            self.lines = Default::default();
            self.cut = false;
        }
    }

    pub fn reset_terminal(&mut self) {
        use alacritty_terminal::vte::ansi::Handler;
        self.grid.lock().reset_state();
        self.lines = Default::default();
        self.cut = false;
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
mod prompt_tests;
#[cfg(test)]
mod tests;

#[cfg(all(test, target_os = "macos"))]
pub(crate) mod openssh_tests;
