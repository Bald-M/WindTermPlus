//! SFTP v3 over the terminal's authenticated OpenSSH master. Paths are
//! length-prefixed bytes, never shell commands or sftp batch input.
use super::*;
use std::{
    io::{self, Read, Write},
    process::{ChildStdin, ChildStdout, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod operations;
#[cfg(all(test, target_os = "macos"))]
mod operations_tests;

pub(super) fn list(socket: &Path, path: PathBuf, hidden: bool) -> Result<Listing, UiError> {
    channel(socket, move |s| s.list(&path, hidden)).map_err(|e| {
        UiError::new("Cannot read SFTP directory", "无法读取 SFTP 目录").with_detail(e)
    })
}

pub(super) fn upload(socket: &Path, local: PathBuf, path: PathBuf) -> io::Result<()> {
    let temp = operations::partial(&path);
    let part = temp.clone();
    let result = channel(socket, move |s| s.upload(&local, &temp, &path));
    // A stalled channel accepts no more requests, so it cannot remove its own
    // partial file. Try once on a new one, without delaying the error.
    if matches!(&result, Err(e) if e.kind() == io::ErrorKind::TimedOut) {
        let socket = socket.to_owned();
        std::thread::spawn(move || {
            let _ = channel(&socket, move |s| s.remove(&part, false));
        });
    }
    result
}

pub(super) fn channel<T: Send + 'static>(
    socket: &Path,
    run: impl FnOnce(&mut Client) -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    let mut child = crate::monitor::channel(socket)
        .args(["-s", "localhost", "sftp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    // A large transfer can take much longer than a directory listing. Time out
    // stalled requests, not an active stream. Never retry a mutation on timeout.
    let activity = Arc::new(AtomicU64::new(0));
    let counter = activity.clone();
    std::thread::spawn(move || {
        let result = Client::new(input, output).and_then(|mut s| {
            s.activity = counter;
            run(&mut s)
        });
        let _ = tx.send(result);
    });
    let mut last = 0;
    let result = loop {
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(result) => break result,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err(io::ErrorKind::BrokenPipe.into());
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let next = activity.load(Ordering::Relaxed);
                if next == last {
                    activity.store(u64::MAX, Ordering::Relaxed);
                    break Err(io::ErrorKind::TimedOut.into());
                }
                last = next;
            }
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    result
}

const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const STATUS: u8 = 101;
const HANDLE: u8 = 102;
const NAME: u8 = 104;

fn number(input: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_be_bytes(bytes))
}

fn string<'a>(data: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let len = number(data)? as usize;
    data.split_off(..len).ok_or(INVALID.into())
}

fn packet(output: &mut impl Read) -> io::Result<Vec<u8>> {
    let len = number(output)?;
    if !(5..=1024 * 1024).contains(&len) {
        return Err(INVALID.into());
    }
    let mut data = vec![0; len as usize];
    output.read_exact(&mut data)?;
    Ok(data)
}

fn os_str(bytes: &[u8]) -> io::Result<&std::ffi::OsStr> {
    if bytes.is_empty() || bytes.len() > 16384 || bytes.contains(&0) {
        return Err(INVALID.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    Ok(std::ffi::OsStr::new(
        std::str::from_utf8(bytes).map_err(|_| INVALID)?,
    ))
}

#[derive(Default)]
pub(super) struct Attributes {
    pub size: Option<u64>,
    pub owner: Option<(u32, u32)>,
    pub mode: Option<u32>,
    pub modified: Option<SystemTime>,
}

impl Attributes {
    pub fn kind(&self) -> u32 {
        self.mode.unwrap_or_default() & 0o170000
    }

    fn read(data: &mut &[u8]) -> io::Result<Self> {
        let flags = number(data)?;
        let mut attrs = Self::default();
        if flags & 1 != 0 {
            attrs.size = Some((u64::from(number(data)?) << 32) | u64::from(number(data)?));
        }
        if flags & 2 != 0 {
            attrs.owner = Some((number(data)?, number(data)?));
        }
        if flags & 4 != 0 {
            attrs.mode = Some(number(data)?);
        }
        if flags & 8 != 0 {
            number(data)?;
            attrs.modified = UNIX_EPOCH.checked_add(Duration::from_secs(number(data)?.into()));
        }
        if flags & 0x80000000 != 0 {
            for _ in 0..number(data)? {
                string(data)?;
                string(data)?;
            }
        }
        Ok(attrs)
    }
}

pub(super) struct Properties {
    pub attrs: Attributes,
    pub target: Option<PathBuf>,
}

pub(super) struct Client<W = ChildStdin, R = ChildStdout> {
    input: W,
    output: R,
    id: u32,
    activity: Arc<AtomicU64>,
}

fn single_name(reply: &[u8]) -> io::Result<PathBuf> {
    if reply[0] != NAME || reply.get(5..9) != Some(&1u32.to_be_bytes()) {
        return Err(INVALID.into());
    }
    Ok(PathBuf::from(os_str(string(&mut &reply[9..])?)?))
}

fn handle(reply: &[u8]) -> io::Result<&[u8]> {
    if reply[0] != HANDLE {
        return Err(INVALID.into());
    }
    string(&mut &reply[5..])
}

impl<W: Write, R: Read> Client<W, R> {
    fn new(mut input: W, mut output: R) -> io::Result<Self> {
        input.write_all(&[0, 0, 0, 5, 1, 0, 0, 0, 3])?; // INIT
        if !packet(&mut output)?.starts_with(&[2, 0, 0, 0, 3]) {
            return Err(INVALID.into());
        }
        Ok(Self {
            input,
            output,
            id: 0,
            activity: Arc::default(),
        })
    }

    // Every request starts with a path or handle. The remaining fields depend
    // on the request type. Only READ and READDIR accept an EOF status.
    fn request(&mut self, kind: u8, arg: &[u8], extra: &[u8]) -> io::Result<Vec<u8>> {
        if self.activity.load(Ordering::Relaxed) == u64::MAX {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.id = self.id.wrapping_add(1);
        if arg.len() + extra.len() > 1024 * 1024 {
            return Err(INVALID.into());
        }
        let len = arg.len() as u32;
        let mut msg = Vec::with_capacity(13 + arg.len() + extra.len());
        msg.extend((len + 9 + extra.len() as u32).to_be_bytes());
        msg.push(kind);
        msg.extend(self.id.to_be_bytes());
        msg.extend(len.to_be_bytes());
        msg.extend(arg);
        msg.extend(extra);
        self.input.write_all(&msg)?;
        let reply = packet(&mut self.output)?;
        if reply[1..5] != self.id.to_be_bytes() {
            return Err(INVALID.into());
        }
        // The master can retain pipe handles after the channel client exits.
        // A late reply must not restart a timed-out transfer or traversal.
        self.activity
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| io::ErrorKind::TimedOut)?;
        if reply[0] == STATUS {
            let status = number(&mut &reply[5..])?;
            match status {
                0 if matches!(kind, 4 | 6 | 10 | 13 | 14 | 15 | 18 | 20) => (),
                1 if matches!(kind, 5 | 12) => (),
                2 => return Err(io::ErrorKind::NotFound.into()),
                3 => return Err(io::ErrorKind::PermissionDenied.into()),
                8 => return Err(io::ErrorKind::Unsupported.into()),
                _ => return Err(io::Error::other(format!("SFTP status {status}"))),
            }
        }
        Ok(reply)
    }

    fn status(&mut self, kind: u8, arg: &[u8], extra: &[u8]) -> io::Result<()> {
        if self.request(kind, arg, extra)?[0] != STATUS {
            return Err(INVALID.into());
        }
        Ok(())
    }

    fn list(&mut self, path: &Path, hidden: bool) -> io::Result<Listing> {
        let directory =
            single_name(&self.request(16, path.as_os_str().as_encoded_bytes(), &[])?)?;
        if !directory.is_absolute() {
            return Err(INVALID.into());
        }
        let entries = self.entries(&directory, hidden, |path, attrs| {
            let kind = attrs.kind();
            let Attributes {
                size,
                mode,
                modified,
                ..
            } = attrs;
            let size = size.filter(|_| matches!(kind, 0 | 0o100000));
            Ok(Entry {
                directory: kind == 0o040000,
                symlink: kind == 0o120000,
                folded: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
                extension: path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
                path,
                mode,
                modified,
                size,
                size_label: size.map(bytes).unwrap_or_default(),
            })
        })?;
        Ok(Listing { directory, entries })
    }

    // Recursive operations need only the path and type. Keep the display
    // labels and sorting keys confined to the visible listing.
    fn entries<T>(
        &mut self,
        directory: &Path,
        hidden: bool,
        mut map: impl FnMut(PathBuf, Attributes) -> io::Result<T>,
    ) -> io::Result<Vec<T>> {
        let raw = directory.as_os_str().as_encoded_bytes();
        let opened = self.request(11, raw, &[])?; // OPENDIR
        let handle = handle(&opened)?;
        let mut wire_budget = 32usize * 1024 * 1024;
        let mut path_budget = wire_budget;
        let mut entries = Vec::new();
        loop {
            let reply = self.request(12, handle, &[])?; // READDIR
            wire_budget = wire_budget.checked_sub(reply.len() + 4).ok_or(INVALID)?;
            if reply[0] == STATUS {
                self.status(4, handle, &[])?; // CLOSE
                return Ok(entries);
            }
            let mut data = &reply[5..];
            let count = number(&mut data)?;
            if reply[0] != NAME || count == 0 {
                return Err(INVALID.into());
            }
            for _ in 0..count {
                let name = string(&mut data)?;
                string(&mut data)?; // longname is display text, not metadata
                let attrs = Attributes::read(&mut data)?;
                if name == b"." || name == b".." || (!hidden && name.starts_with(b".")) {
                    continue;
                }
                if name.contains(&b'/') || entries.len() >= 100_000 {
                    return Err(INVALID.into());
                }
                path_budget = path_budget
                    .checked_sub(raw.len() + 1 + name.len())
                    .ok_or(INVALID)?;
                let name = os_str(name)?;
                entries.push(map(directory.join(name), attrs)?);
            }
        }
    }
}

#[cfg(test)]
fn read_dir(
    input: impl Write,
    output: impl Read,
    path: &Path,
    hidden: bool,
) -> io::Result<Listing> {
    Client::new(input, output)?.list(path, hidden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_oversize_packets_and_mismatched_request_ids() {
        assert!(packet(&mut &u32::MAX.to_be_bytes()[..]).is_err());
        let replies = [
            0, 0, 0, 5, 2, 0, 0, 0, 3, 0, 0, 0, 9, 101, 0, 0, 0, 2, 0, 0, 0, 3,
        ];
        let read = |data: &[u8]| {
            read_dir(io::sink(), data, Path::new("."), false)
                .err()
                .unwrap()
                .kind()
        };
        assert_eq!(read(&replies), INVALID);
        let mut denied = replies;
        denied[17] = 1;
        assert_eq!(read(&denied), io::ErrorKind::PermissionDenied);
    }

    #[cfg(unix)]
    #[test]
    fn remote_paths_preserve_non_utf8_bytes_and_reject_nul() {
        use std::os::unix::ffi::OsStrExt;
        let path = b"/folder-\xff";
        assert_eq!(os_str(path).unwrap().as_bytes(), path);
        assert!(os_str(b"/bad\0name").is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn subsystem_handles_empty_and_hidden_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("目录 'one' [1]");
        fs::create_dir(&path).unwrap();
        fs::write(path.join(".file"), "abc").unwrap();
        for hidden in [false, true] {
            let mut server = std::process::Command::new("/usr/libexec/sftp-server")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let result = read_dir(
                server.stdin.take().unwrap(),
                server.stdout.take().unwrap(),
                &path,
                hidden,
            );
            server.wait().unwrap();
            let listing = result.unwrap();
            assert_eq!(listing.directory, path.canonicalize().unwrap());
            assert_eq!(listing.entries.len(), usize::from(hidden));
            if hidden {
                assert_eq!(listing.entries[0].size, Some(3));
                assert!(listing.entries[0].modified.is_some());
            }
        }
    }
}
