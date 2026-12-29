//! Read-only SFTP v3 over the terminal's authenticated OpenSSH master.
//! Paths are length-prefixed bytes, never shell commands or sftp batch input.
use super::*;
use std::{
    io::{self, Read, Write},
    process::Stdio,
    time::{Duration, UNIX_EPOCH},
};

pub(super) fn list(socket: &Path, path: PathBuf, hidden: bool) -> Result<Listing, UiError> {
    let failed = || UiError::new("Cannot read SFTP directory", "无法读取 SFTP 目录");
    let mut child = crate::monitor::channel(socket)
        .args(["-s", "localhost", "sftp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| failed().with_detail(e))?;
    let input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_dir(
            input,
            output.take(32 * 1024 * 1024),
            &path,
            hidden,
        ));
    });
    let result = rx.recv_timeout(Duration::from_secs(15));
    // Ending the subsystem also releases its directory handle.
    let _ = child.kill();
    let _ = child.wait();
    result
        .map_err(|_| failed())?
        .map_err(|e| failed().with_detail(e))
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

fn read_dir(
    mut input: impl Write,
    mut output: impl Read,
    path: &Path,
    hidden: bool,
) -> io::Result<Listing> {
    // INIT, VERSION
    input.write_all(&[0, 0, 0, 5, 1, 0, 0, 0, 3])?;
    if !packet(&mut output)?.starts_with(&[2, 0, 0, 0, 3]) {
        return Err(INVALID.into());
    }
    let mut id = 0u32;
    let mut request = |kind: u8, arg: &[u8]| -> io::Result<Vec<u8>> {
        id += 1;
        let len = u32::try_from(arg.len()).map_err(|_| INVALID)?;
        input.write_all(&(len + 9).to_be_bytes())?;
        input.write_all(&[kind])?;
        input.write_all(&id.to_be_bytes())?;
        input.write_all(&len.to_be_bytes())?;
        input.write_all(arg)?;
        let reply = packet(&mut output)?;
        if reply[1..5] != id.to_be_bytes() {
            return Err(INVALID.into());
        }
        if reply[0] == STATUS {
            let status = number(&mut &reply[5..])?;
            match status {
                1 if kind == 12 => (),
                2 => return Err(io::ErrorKind::NotFound.into()),
                3 => return Err(io::ErrorKind::PermissionDenied.into()),
                _ => return Err(io::Error::other(format!("SFTP status {status}"))),
            }
        }
        Ok(reply)
    };
    let real = request(16, path.as_os_str().as_encoded_bytes())?; // REALPATH
    if real[0] != NAME || real.get(5..9) != Some(&1u32.to_be_bytes()) {
        return Err(INVALID.into());
    }
    let raw = string(&mut &real[9..])?;
    let directory = PathBuf::from(os_str(raw)?);
    if !directory.is_absolute() {
        return Err(INVALID.into());
    }
    let opened = request(11, raw)?; // OPENDIR
    if opened[0] != HANDLE {
        return Err(INVALID.into());
    }
    let handle = string(&mut &opened[5..])?;
    // Each stored entry repeats the canonical directory, unlike the wire format.
    let mut path_budget = 32usize * 1024 * 1024;
    let mut entries = Vec::new();
    loop {
        let reply = request(12, handle)?; // READDIR
        let mut data = &reply[5..];
        let count = number(&mut data)?;
        if reply[0] == STATUS && count == 1 {
            // SSH_FX_EOF
            return Ok(Listing { directory, entries });
        }
        if reply[0] != NAME || count == 0 {
            return Err(INVALID.into());
        }
        for _ in 0..count {
            let name = string(&mut data)?;
            string(&mut data)?; // longname is display text, not metadata
            let flags = number(&mut data)?;
            let size = if flags & 1 != 0 {
                Some((u64::from(number(&mut data)?) << 32) | u64::from(number(&mut data)?))
            } else {
                None
            };
            if flags & 2 != 0 {
                data.split_off(..8).ok_or(INVALID)?; // uid and gid
            }
            let mode = (flags & 4 != 0).then(|| number(&mut data)).transpose()?;
            let modified = if flags & 8 != 0 {
                number(&mut data)?;
                UNIX_EPOCH.checked_add(Duration::from_secs(number(&mut data)?.into()))
            } else {
                None
            };
            if flags & 0x80000000 != 0 {
                for _ in 0..number(&mut data)? {
                    string(&mut data)?;
                    string(&mut data)?;
                }
            }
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
            let kind = mode.unwrap_or_default() & 0o170000;
            let size = size.filter(|_| matches!(kind, 0 | 0o100000));
            let path = directory.join(name);
            entries.push(Entry {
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
            });
        }
    }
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
