//! Shell integration marks (OSC 133, OSC 7 and a private edit buffer report).
//!
//! The terminal parser ignores these sequences. A tap on the PTY reader copies
//! them and asks the parser for the cursor position right after each one, so a
//! mark is applied in order with the grid it describes.
use alacritty_terminal::{
    event::{OnResize, WindowSize},
    tty::{ChildEvent, EventedPty, EventedReadWrite},
};
use polling::{Event, PollMode, Poller};
use std::{
    collections::VecDeque,
    io::{self, Read},
    sync::{Arc, Mutex},
};

// A request for an unassigned private mode labels the position report as ours.
const QUERY: &[u8] = b"\x1b[?7337$p\x1b[6n";
const LABEL: &str = "\x1b[?7337;0$y";
const LIMIT: usize = 8 * 1024;
const NAMES_LIMIT: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editor {
    Zsh,
    Bash,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The shell has not reported anything yet.
    #[default]
    Unknown,
    Prompt,
    Input,
    Running,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Report {
    pub text: String,
    pub at_end: bool,
    pub cursor: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
enum Mark {
    Prompt,
    Input,
    Running,
    Done(Option<i32>),
    Directory(String),
    Line(Option<Report>),
    Shell(String),
    Editor(Editor, Tab),
    Commands(String),
    Locals(String),
    InvalidNames,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Native,
    Commands,
    Standard,
}

impl Tab {
    pub fn allows(self, subcommand: bool) -> bool {
        self == Self::Standard || (self == Self::Commands && !subcommand)
    }
}

#[derive(Default)]
struct Vocabulary {
    id: String,
    commands: Option<Arc<str>>,
    locals: Option<Arc<str>>,
}

#[derive(Default)]
pub(crate) struct State {
    queue: VecDeque<Mark>,
    armed: bool,
    pub phase: Phase,
    /// Screen row and column where the input starts.
    pub column: Option<(usize, usize)>,
    /// `Some(None)` means that the line editor is in a state we cannot predict.
    pub report: Option<Option<Report>>,
    pub exit: Option<i32>,
    pub directory: Option<String>,
    pub editor: Option<Editor>,
    pub tab: Tab,
    // Nested shells share a PTY, but each reports only changes to its own names.
    names: Vocabulary,
    previous: VecDeque<Vocabulary>,
}

impl State {
    /// Consume the parser's answers to our own queries. Everything else belongs to the child.
    pub fn answer(&mut self, text: &str) -> bool {
        if text == LABEL && !self.queue.is_empty() {
            self.armed = true;
            return true;
        }
        if !std::mem::take(&mut self.armed) {
            return false;
        }
        let position = text
            .strip_prefix("\x1b[")
            .and_then(|s| s.strip_suffix('R'))
            .and_then(|s| s.split_once(';'))
            .and_then(|(row, column)| {
                Some((row.parse::<usize>().ok()?, column.parse::<usize>().ok()?))
            });
        let (Some((row, column)), Some(mark)) = (position, self.queue.pop_front()) else {
            return false;
        };
        self.apply(mark, (row.saturating_sub(1), column.saturating_sub(1)));
        true
    }

    fn apply(&mut self, mark: Mark, position: (usize, usize)) {
        match mark {
            Mark::Prompt => self.enter(Phase::Prompt),
            Mark::Input => {
                self.enter(Phase::Input);
                self.column = Some(position);
            }
            Mark::Running => self.enter(Phase::Running),
            Mark::Done(code) => {
                self.enter(Phase::Running);
                self.exit = code;
            }
            Mark::Directory(path) => self.directory = Some(path),
            Mark::Shell(id) => {
                self.names = self
                    .previous
                    .iter()
                    .position(|n| n.id == id)
                    .and_then(|index| self.previous.remove(index))
                    .unwrap_or_else(|| Vocabulary {
                        id,
                        ..Default::default()
                    });
            }
            Mark::Commands(names) => self.names.commands = Some(names.into()),
            Mark::Locals(names) => self.names.locals = Some(names.into()),
            Mark::InvalidNames => {
                self.names = Vocabulary::default();
                self.tab = Tab::Native;
            }
            Mark::Editor(editor, tab) => {
                self.editor = Some(editor);
                if self.names.commands.is_some() && self.names.locals.is_some() {
                    self.tab = tab;
                }
            }
            Mark::Line(report) => {
                self.phase = Phase::Input;
                self.report = Some(report);
            }
        }
    }

    pub fn command_names(&self) -> (Arc<str>, Arc<str>) {
        (
            self.names.commands.clone().unwrap_or_default(),
            self.names.locals.clone().unwrap_or_default(),
        )
    }

    fn enter(&mut self, phase: Phase) {
        if phase == Phase::Prompt && !self.names.id.is_empty() {
            self.previous.push_front(std::mem::take(&mut self.names));
            self.previous.truncate(8);
        }
        if phase != Phase::Input {
            self.editor = None;
            self.tab = Tab::Native;
        }
        self.phase = phase;
        self.column = None;
        self.report = None;
    }

    /// The user submitted or abandoned the line. Wait for the next prompt.
    pub fn submitted(&mut self) {
        if self.phase != Phase::Unknown {
            self.enter(Phase::Running);
        }
    }
}

fn decode(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(b) = rest.next() {
        if b == b'%' {
            let hex = [rest.next()?, rest.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(b);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    (path.starts_with('/') && !path.chars().any(char::is_control)).then_some(path)
}

fn parse(payload: &[u8]) -> Option<Mark> {
    let payload = std::str::from_utf8(payload).ok()?;
    let (kind, value) = payload.split_once(';')?;
    match kind {
        "133" => {
            let mut fields = value.split(';');
            Some(match fields.next()? {
                "A" => Mark::Prompt,
                "B" => Mark::Input,
                "C" => Mark::Running,
                "D" => Mark::Done(fields.next().and_then(|code| code.parse().ok())),
                _ => return None,
            })
        }
        "7" => {
            let value = value.strip_prefix("file://")?;
            Some(Mark::Directory(decode(&value[value.find('/')?..])?))
        }
        "7337" if value.starts_with("shell;") => {
            let id = &value[6..];
            (!id.is_empty()
                && id.len() <= 48
                && id.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
            .then(|| Mark::Shell(id.into()))
        }
        "7337" if value.starts_with("editor;") => {
            let (shell, binding) = value[7..].split_once(';')?;
            let editor = match shell {
                "zsh" => Editor::Zsh,
                "bash" => Editor::Bash,
                _ => return None,
            };
            Some(Mark::Editor(
                editor,
                match binding {
                    "tab" => Tab::Standard,
                    "commands" => Tab::Commands,
                    _ => Tab::Native,
                },
            ))
        }
        "7337" if value.starts_with("commands;") => Some(Mark::Commands(value[9..].into())),
        "7337" if value.starts_with("locals;") => Some(Mark::Locals(value[7..].into())),
        "7337" => Some(Mark::Line(
            match value.splitn(3, ';').collect::<Vec<_>>()[..] {
                ["input", end, text] if !text.chars().any(char::is_control) => Some(Report {
                    text: text.into(),
                    at_end: end == "1",
                    cursor: end.strip_prefix('@').and_then(|n| n.parse().ok()),
                }),
                _ => None,
            },
        )),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scan {
    Ground,
    Escape,
    Osc,
    End,
}

pub(crate) struct Tap<R> {
    source: R,
    log: Option<super::log::Sink>,
    state: Arc<Mutex<State>>,
    scan: Scan,
    payload: Vec<u8>,
    spill: VecDeque<u8>,
}

impl<R> Tap<R> {
    fn new(source: R, state: Arc<Mutex<State>>) -> Self {
        Self {
            source,
            log: None,
            state,
            scan: Scan::Ground,
            payload: Vec::new(),
            spill: VecDeque::new(),
        }
    }

    // Queue a completed mark. Returns whether to ask for the cursor position here.
    fn finish(&mut self) -> bool {
        let payload = std::mem::take(&mut self.payload);
        let names = payload.starts_with(b"7337;commands;") || payload.starts_with(b"7337;locals;");
        let mark =
            if names && (payload.len() > NAMES_LIMIT || std::str::from_utf8(&payload).is_err()) {
                // A changed prefix list we could not read invalidates the old one.
                Some(Mark::InvalidNames)
            } else if !names && payload.len() > LIMIT {
                payload.starts_with(b"7337;").then_some(Mark::Line(None))
            } else {
                parse(&payload)
            };
        let Some(mark) = mark else { return false };
        self.state.lock().unwrap().queue.push_back(mark);
        true
    }

    fn step(&mut self, byte: u8) -> bool {
        match (self.scan, byte) {
            (Scan::Ground, 0x1b) => self.scan = Scan::Escape,
            (Scan::Ground, _) => (),
            (Scan::Escape, b']') => {
                self.payload.clear();
                self.scan = Scan::Osc;
            }
            (Scan::Escape, 0x1b) => (),
            (Scan::Escape, _) => self.scan = Scan::Ground,
            (Scan::Osc, 0x07) => {
                self.scan = Scan::Ground;
                return self.finish();
            }
            (Scan::Osc, 0x1b) => self.scan = Scan::End,
            (Scan::Osc, 0x18 | 0x1a) => self.scan = Scan::Ground,
            (Scan::Osc, _) => {
                if self.payload.len() <= NAMES_LIMIT {
                    self.payload.push(byte);
                }
            }
            (Scan::End, b'\\') => {
                self.scan = Scan::Ground;
                return self.finish();
            }
            // Another escape sequence cut this one short.
            (Scan::End, _) => {
                self.scan = Scan::Escape;
                return self.step(byte);
            }
        }
        false
    }
}

impl<R: Read> Read for Tap<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.spill.is_empty() {
            return self.spill.read(buf);
        }
        // Queries are at most twice as long as the shortest mark. Leave room for
        // them, because the caller only returns for the rest on new PTY output.
        let room = (buf.len() / 4).max(1).min(buf.len());
        let count = self.source.read(&mut buf[..room])?;
        if self
            .log
            .as_ref()
            .is_some_and(|log| !log.record(&buf[..count]))
        {
            self.log = None;
        }
        if self.scan == Scan::Ground && !buf[..count].contains(&0x1b) {
            return Ok(count);
        }
        let mut out = Vec::new();
        let mut copied = 0;
        for index in 0..count {
            if self.step(buf[index]) {
                out.extend_from_slice(&buf[copied..=index]);
                out.extend_from_slice(QUERY);
                copied = index + 1;
            }
        }
        if copied == 0 {
            return Ok(count);
        }
        out.extend_from_slice(&buf[copied..count]);
        let fits = out.len().min(buf.len());
        buf[..fits].copy_from_slice(&out[..fits]);
        self.spill.extend(&out[fits..]);
        Ok(fits)
    }
}

/// The platform PTY with the tap in front of its reader.
pub(super) struct Tapped<P>(Tap<Output<P>>);

pub(super) struct Output<P>(P);

impl<P: EventedReadWrite> Read for Output<P> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.0.reader().read(buf);
        // Linux reports a closed terminal as an error. The event loop would then
        // drop what it has read but not parsed yet, such as the last output.
        #[cfg(target_os = "linux")]
        if matches!(&read, Err(e) if e.raw_os_error() == Some(rustix::io::Errno::IO.raw_os_error()))
        {
            return Ok(0);
        }
        read
    }
}

impl<P> Tapped<P> {
    pub fn new(pty: P, state: Arc<Mutex<State>>, log: Option<super::log::Sink>) -> Self {
        let mut tap = Tap::new(Output(pty), state);
        tap.log = log;
        Self(tap)
    }

    fn pty(&mut self) -> &mut P {
        &mut self.0.source.0
    }
}

impl<P: EventedReadWrite> EventedReadWrite for Tapped<P> {
    type Reader = Tap<Output<P>>;
    type Writer = P::Writer;

    unsafe fn register(
        &mut self,
        poll: &Arc<Poller>,
        interest: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        // SAFETY: the event loop upholds the inner PTY's contract through this wrapper.
        unsafe { self.pty().register(poll, interest, mode) }
    }

    fn reregister(
        &mut self,
        poll: &Arc<Poller>,
        interest: Event,
        mode: PollMode,
    ) -> io::Result<()> {
        self.pty().reregister(poll, interest, mode)
    }

    fn deregister(&mut self, poll: &Arc<Poller>) -> io::Result<()> {
        self.pty().deregister(poll)
    }

    fn reader(&mut self) -> &mut Self::Reader {
        &mut self.0
    }

    fn writer(&mut self) -> &mut Self::Writer {
        self.pty().writer()
    }
}

impl<P: EventedPty> EventedPty for Tapped<P> {
    fn next_child_event(&mut self) -> Option<ChildEvent> {
        self.pty().next_child_event()
    }
}

impl<P: EventedReadWrite + OnResize> OnResize for Tapped<P> {
    fn on_resize(&mut self, size: WindowSize) {
        self.pty().on_resize(size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(chunks: &[&[u8]], size: usize) -> (Vec<u8>, Vec<Mark>) {
        let state = Arc::new(Mutex::new(State::default()));
        let mut out = Vec::new();
        let mut tap = Tap::new(io::empty(), state.clone());
        for chunk in chunks {
            // Keep the scanner state while swapping in the next chunk.
            let mut next = Tap::new(*chunk, state.clone());
            next.scan = tap.scan;
            next.payload = std::mem::take(&mut tap.payload);
            let mut buf = vec![0; size];
            loop {
                let n = next.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&buf[..n]);
            }
            tap.scan = next.scan;
            tap.payload = next.payload;
        }
        let marks = state.lock().unwrap().queue.drain(..).collect();
        (out, marks)
    }

    #[test]
    fn marks_survive_any_chunk_boundary_and_other_output_is_untouched() {
        let input =
            b"a\x1b]133;D;3\x07\x1b]7;file://h/tmp/a%20b\x1b\\\x1b[31m\x1b]0;t\x07b\x1b]133;B\x07";
        let expected = [
            Mark::Done(Some(3)),
            Mark::Directory("/tmp/a b".into()),
            Mark::Input,
        ];
        for split in 0..input.len() {
            for size in [3, 64, 4096] {
                let (head, tail) = input.split_at(split);
                let (out, marks) = drain(&[head, tail], size);
                assert_eq!(marks, expected, "{split} {size}");
                let text = String::from_utf8(out).unwrap();
                let query = std::str::from_utf8(QUERY).unwrap();
                assert_eq!(text.matches(query).count(), 3);
                assert_eq!(text.replace(query, "").as_bytes(), input);
            }
        }
    }

    #[test]
    fn malformed_and_oversized_marks_are_harmless() {
        let long = [b"\x1b]7337;input;1;", &[b'x'; LIMIT + 9][..], b"\x07"].concat();
        assert_eq!(drain(&[&long], 1 << 16).1, [Mark::Line(None)]);
        for bad in ["133", "133;Z", "7;file://h", "7;file:///%zz", "0;title"] {
            assert_eq!(parse(bad.as_bytes()), None, "{bad}");
        }
        assert_eq!(parse(b"7337;busy"), Some(Mark::Line(None)));
        assert_eq!(
            parse("7337;input;1;echo 你;好".as_bytes()),
            Some(Mark::Line(Some(Report {
                text: "echo 你;好".into(),
                at_end: true,
                cursor: None,
            })))
        );
    }

    #[test]
    fn incomplete_dictionaries_cannot_enable_tab_from_a_stale_prefix_list() {
        let mut state = State::default();
        for payload in [
            b"133;A".as_slice(),
            b"7337;shell;1-2",
            b"7337;commands;grep",
            b"7337;locals;alias",
            b"7337;editor;zsh;tab",
        ] {
            state.apply(parse(payload).unwrap(), (0, 0));
        }
        assert!(state.tab.allows(false));
        for bad in [
            [
                b"\x1b]7337;commands;".as_slice(),
                &[b'x'; NAMES_LIMIT],
                b"\x07",
            ]
            .concat(),
            b"\x1b]7337;locals;\xff\x07".to_vec(),
        ] {
            let input = [
                b"\x1b]133;A\x07\x1b]7337;shell;1-2\x07".as_slice(),
                &bad,
                b"\x1b]7337;editor;zsh;tab\x07",
            ]
            .concat();
            for mark in drain(&[&input], 4096).1 {
                state.apply(mark, (0, 0));
            }
            assert!(!state.tab.allows(false));
        }
    }

    #[test]
    fn answers_for_the_child_are_never_swallowed() {
        let mut state = State::default();
        assert!(!state.answer("\x1b[4;9R"));
        assert!(!state.answer(LABEL));
        state.queue.push_back(Mark::Input);
        assert!(!state.answer("\x1b[4;9R"));
        assert!(state.answer(LABEL) && state.answer("\x1b[4;9R"));
        assert_eq!((state.phase, state.column), (Phase::Input, Some((3, 8))));
        assert!(!state.answer("\x1b[4;9R"));
        state.submitted();
        assert_eq!((state.phase, state.column), (Phase::Running, None));
    }
}
