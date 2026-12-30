//! Opt-in output logging. A bounded queue keeps file I/O and terminal
//! formatting off the PTY reader thread.
use crate::language::UiError;
use alacritty_terminal::vte;
use chrono::Local;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    time::{Duration, Instant},
};

const DEFAULT_NAME: &str = "%n_%Y-%m-%d_%H-%M-%S.log";

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum LogMode {
    #[default]
    Off,
    Printable,
    All,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum LogExisting {
    #[default]
    Create,
    Overwrite,
    Append,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LogOptions {
    pub mode: LogMode,
    pub existing: LogExisting,
    pub file: String,
    pub pattern: String,
    pub max_mib: u16,
    #[serde(flatten)]
    pub other: crate::Unknown,
}

impl Default for LogOptions {
    fn default() -> Self {
        Self {
            mode: LogMode::Off,
            existing: LogExisting::Create,
            file: DEFAULT_NAME.into(),
            pattern: "[%Y-%m-%d %H:%M:%S] %v".into(),
            max_mib: 0,
            other: Default::default(),
        }
    }
}

fn invalid() -> UiError {
    UiError::new(
        "Check the log filename and date format. Printable logs need exactly one %v.",
        "请检查日志文件名和日期格式。可打印输出的格式须包含一个 %v。",
    )
}

// Split before chrono expands its own %n (newline) and %v (date). An
// escaped %% always denotes a literal percent, including before a marker.
fn parts(template: &str, marker: u8) -> Result<Vec<&str>, UiError> {
    if template.is_empty() || template.chars().any(char::is_control) {
        return Err(invalid());
    }
    let mut pos = 0;
    let mut start = 0;
    let bytes = template.as_bytes();
    let mut fields = Vec::new();
    while pos + 1 < bytes.len() {
        if bytes[pos] == b'%' {
            if bytes[pos + 1] == marker {
                fields.push(&template[start..pos]);
                start = pos + 2;
            }
            pos += 2;
        } else {
            pos += 1;
        }
    }
    fields.push(&template[start..]);
    // Some chrono directives are parse-only. Check actual formatting
    // before opening a file so an invalid template cannot erase a log.
    let now = Local::now();
    for field in &fields {
        std::fmt::write(&mut String::new(), format_args!("{}", now.format(field)))
            .map_err(|_| invalid())?;
    }
    Ok(fields)
}

impl LogOptions {
    // A picker returns a literal path. An unrepresentable name must fail
    // validation instead of overwriting a different, lossy spelling.
    pub(crate) fn picked_path(path: &Path) -> String {
        path.to_str().unwrap_or_default().replace('%', "%%")
    }

    pub(crate) fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub(crate) fn validate(&self) -> Result<(), UiError> {
        if self.mode != LogMode::Off {
            self.path("session")?;
            if self.mode == LogMode::Printable && parts(&self.pattern, b'v')?.len() != 2 {
                return Err(invalid());
            }
        }
        Ok(())
    }

    fn path(&self, name: &str) -> Result<PathBuf, UiError> {
        let name: String = name
            .chars()
            .take(64)
            .map(|c| {
                if c.is_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let now = Local::now();
        let expanded = parts(&self.file, b'n')?
            .iter()
            .map(|part| now.format(part).to_string())
            .collect::<Vec<_>>()
            .join(if name.is_empty() { "session" } else { &name });
        if expanded.trim().is_empty() || expanded.chars().any(char::is_control) {
            return Err(invalid());
        }
        let path = crate::connection::expand_home(&expanded);
        if path.file_name().is_none() {
            return Err(invalid());
        }
        if path.is_absolute() {
            Ok(path)
        } else if path.components().count() == 1 {
            Ok(crate::connection::home()
                .join("WindTermPlus/logs")
                .join(path))
        } else {
            Err(UiError::new(
                "Use an absolute log path or a filename.",
                "请填写日志文件名或绝对路径。",
            ))
        }
    }

    fn open_output(&self, path: &Path) -> io::Result<File> {
        let mut file = open_file(path, self.existing);
        // Simultaneous panes can have the same title and start second. Only
        // the built-in template is allowed to choose another destination.
        if self.existing == LogExisting::Create && self.file == DEFAULT_NAME {
            for suffix in 1..=999 {
                if !matches!(&file, Err(e) if e.kind() == io::ErrorKind::AlreadyExists) {
                    break;
                }
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or(io::ErrorKind::InvalidInput)?;
                let next = path.with_file_name(format!("{stem}-{suffix}.log"));
                file = open_file(&next, LogExisting::Create);
            }
        }
        file
    }
}

fn open_file(path: &Path, existing: LogExisting) -> io::Result<File> {
    let mut open = OpenOptions::new();
    open.create(true)
        .write(true)
        .create_new(existing == LogExisting::Create)
        .append(existing == LogExisting::Append);
    #[cfg(unix)]
    {
        use rustix::fs::OFlags;
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: inspect the link itself.
        open.share_mode(0).custom_flags(0x00200000);
    }
    // Validate the opened file before any truncation, even in overwrite mode.
    let file = open.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    #[cfg(unix)]
    {
        use rustix::fs::{FlockOperation, flock};
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        flock(&file, FlockOperation::NonBlockingLockExclusive)?;
    }
    Ok(file)
}

#[derive(Default)]
struct Text(String);

impl vte::Perform for Text {
    fn print(&mut self, c: char) {
        self.0.push(c);
    }
    fn execute(&mut self, byte: u8) {
        if matches!(byte, b'\n' | b'\t') {
            self.0.push(byte as char);
        }
    }
}

struct Printable {
    parser: vte::Parser,
    before: String,
    after: String,
    end: Option<String>,
}

impl Printable {
    fn format(&mut self, bytes: &[u8]) -> String {
        let mut captured = Text::default();
        self.parser.advance(&mut captured, bytes);
        let mut out = String::new();
        for part in captured.0.split_inclusive('\n') {
            if self.end.is_none() {
                let now = Local::now();
                out.push_str(&now.format(&self.before).to_string());
                self.end = Some(now.format(&self.after).to_string());
            }
            if let Some(line) = part.strip_suffix('\n') {
                out.push_str(line);
                out.push_str(&self.end.take().unwrap_or_default());
                out.push('\n');
            } else {
                out.push_str(part);
            }
        }
        out
    }
}

struct Writer {
    file: File,
    overwrite: bool,
    left: u64,
    printable: Option<Printable>,
}

impl Writer {
    fn open(opts: &LogOptions, name: &str) -> Result<Option<Self>, UiError> {
        if opts.mode == LogMode::Off {
            return Ok(None);
        }
        opts.validate()?;
        let path = opts.path(name)?;
        let error = |e| UiError::new("Cannot open session log", "无法打开会话日志").with_detail(e);
        let printable = if opts.mode == LogMode::Printable {
            let format = parts(&opts.pattern, b'v')?;
            Some(Printable {
                parser: vte::Parser::new(),
                before: format[0].into(),
                after: format[1].into(),
                end: None,
            })
        } else {
            None
        };
        let default_dir = crate::connection::home().join("WindTermPlus/logs");
        if path.parent() == Some(default_dir.as_path()) {
            fs::create_dir_all(default_dir).map_err(error)?;
        }
        let file = opts.open_output(&path).map_err(error)?;
        let overwrite = opts.existing == LogExisting::Overwrite;
        let left = if opts.max_mib == 0 {
            u64::MAX
        } else {
            let used = if overwrite {
                0
            } else {
                file.metadata().map_err(error)?.len()
            };
            (u64::from(opts.max_mib) * 1024 * 1024).saturating_sub(used)
        };
        Ok(Some(Self {
            file,
            overwrite,
            left,
            printable,
        }))
    }

    fn push(&mut self, bytes: &[u8]) -> io::Result<bool> {
        if let Some(text) = &mut self.printable {
            let formatted = text.format(bytes);
            self.write(formatted.as_bytes())
        } else {
            self.write(bytes)
        }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<bool> {
        let mut n = (bytes.len() as u64).min(self.left) as usize;
        if self.printable.is_some() && n < bytes.len() {
            while n > 0 && bytes[n] & 0xc0 == 0x80 {
                n -= 1;
            }
        }
        // The PTY may fail to start after the file is opened. Leave the
        // previous contents untouched until there is something to record.
        if self.overwrite && n != 0 {
            self.file.set_len(0)?;
            self.overwrite = false;
        }
        self.file.write_all(&bytes[..n])?;
        self.left -= n as u64;
        if n < bytes.len() {
            self.left = 0;
        }
        Ok(self.left == 0)
    }

    fn finish(&mut self) -> io::Result<()> {
        if let Some(end) = self.printable.as_mut().and_then(|text| text.end.take()) {
            self.write(end.as_bytes())?;
        }
        Ok(())
    }

    fn drain(mut self, rx: Receiver<Vec<u8>>) -> io::Result<bool> {
        for chunk in rx {
            if self.push(&chunk)? {
                return Ok(true);
            }
        }
        self.finish()?;
        Ok(false)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.finish();
        // A concurrently spawned PTY can briefly inherit the descriptor before exec.
        #[cfg(unix)]
        let _ = rustix::fs::flock(&self.file, rustix::fs::FlockOperation::Unlock);
    }
}

type Queue = Mutex<Option<SyncSender<Vec<u8>>>>;

pub(super) struct Sink {
    queue: Arc<Queue>,
    report: mpsc::Sender<UiError>,
}

impl Sink {
    // Once the disk falls behind, stop recording and tell the user. A
    // partial log must never silently resume with a gap in the middle.
    pub fn record(&self, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        let queue = self.queue.lock().unwrap();
        let Some(sender) = queue.as_ref() else {
            return false;
        };
        match sender.try_send(bytes.to_vec()) {
            Ok(()) => true,
            Err(TrySendError::Disconnected(_)) => false,
            Err(TrySendError::Full(_)) => {
                let _ = self.report.send(UiError::new(
                    "Logging stopped because the disk could not keep up.",
                    "日志写入速度不足，已停止记录。",
                ));
                false
            }
        }
    }
}

struct Job {
    queue: Weak<Queue>,
    drained: Receiver<()>,
}

/// Keep track of pending writes even after a pane has been closed. Weak
/// references let ordinary PTY shutdown close the queue without waiting.
#[derive(Default)]
pub(crate) struct Writers(Vec<Job>);

impl Writers {
    pub(super) fn start(
        &mut self,
        opts: &LogOptions,
        name: &str,
        ctx: &egui::Context,
    ) -> Result<Option<(Sink, Receiver<UiError>)>, UiError> {
        let Some(writer) = Writer::open(opts, name)? else {
            return Ok(None);
        };
        let (queue, rx) = mpsc::sync_channel::<Vec<u8>>(32);
        let (report, errors) = mpsc::channel();
        let sink = Sink {
            queue: Arc::new(Mutex::new(Some(queue))),
            report: report.clone(),
        };
        let ctx = ctx.clone();
        let (done, drained) = mpsc::channel();
        std::thread::Builder::new()
            .name("session log".into())
            .spawn(move || {
                let result = writer.drain(rx);
                let _ = done.send(());
                let message = match result {
                    Ok(false) => return,
                    Ok(true) => UiError::new(
                        "Session log size limit reached.",
                        "会话日志已达到大小上限。",
                    ),
                    Err(e) => UiError::new("Failed to write the session log", "会话日志写入失败")
                        .with_detail(e),
                };
                let _ = report.send(message);
                ctx.request_repaint();
            })
            .map_err(|e| {
                UiError::new("Cannot start the log writer", "无法启动日志写入线程").with_detail(e)
            })?;
        self.0
            .retain(|job| matches!(job.drained.try_recv(), Err(TryRecvError::Empty)));
        self.0.push(Job {
            queue: Arc::downgrade(&sink.queue),
            drained,
        });
        Ok(Some((sink, errors)))
    }

    pub(crate) fn finish(&mut self) {
        for job in &self.0 {
            if let Some(queue) = job.queue.upgrade() {
                queue.lock().unwrap().take();
            }
        }
        // Bound the whole shutdown, including any stalled network filesystems.
        let deadline = Instant::now() + Duration::from_secs(2);
        for job in self.0.drain(..) {
            let _ = job
                .drained
                .recv_timeout(deadline.saturating_duration_since(Instant::now()));
        }
    }
}

#[cfg(test)]
mod tests;
