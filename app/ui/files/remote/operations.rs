//! Operations on the same SFTP subsystem as the directory listing.
use super::*;
use std::io::ErrorKind;

const CHUNK: usize = 64 * 1024;
const WALK_BUDGET: usize = 64 * 1024 * 1024;

fn raw(path: &Path) -> &[u8] {
    path.as_os_str().as_encoded_bytes()
}

/// An unpredictable hidden name next to the destination of an upload.
pub(super) fn partial(path: &Path) -> PathBuf {
    use std::hash::{BuildHasher, RandomState};
    let tag = RandomState::new().hash_one(path);
    path.with_file_name(format!(".windterm-{tag:016x}.part"))
}

/// Move a finished download to a name that must still be free.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn publish(temp: &Path, local: &Path) -> io::Result<()> {
    use rustix::{
        fs::{CWD, RenameFlags, renameat_with},
        io::Errno,
    };
    match renameat_with(CWD, temp, CWD, local, RenameFlags::NOREPLACE) {
        // exFAT and some network file systems cannot rename exclusively.
        // The first two are the same number on Linux.
        Err(e) if [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOSYS].contains(&e) => {
            publish_reserved(temp, local)
        }
        result => Ok(result?),
    }
}

/// Reserve the name with an empty item, which fails if it is taken, and replace that.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(super) fn publish_reserved(temp: &Path, local: &Path) -> io::Result<()> {
    let directory = temp.is_dir();
    if directory {
        fs::create_dir(local)?;
    } else {
        fs::File::create_new(local)?;
    }
    fs::rename(temp, local).inspect_err(|_| {
        let _ = if directory {
            fs::remove_dir(local)
        } else {
            fs::remove_file(local)
        };
    })
}

fn encoded(path: &Path) -> Vec<u8> {
    let name = raw(path);
    let mut out = (name.len() as u32).to_be_bytes().to_vec();
    out.extend(name);
    out
}

impl<W: Write, R: Read> Client<W, R> {
    fn lstat(&mut self, path: &Path) -> io::Result<Attributes> {
        let reply = self.request(7, raw(path), &[])?;
        if reply[0] != 105 {
            // ATTRS
            return Err(INVALID.into());
        }
        Attributes::read(&mut &reply[5..])
    }

    pub fn properties(&mut self, path: &Path) -> io::Result<Properties> {
        let attrs = self.lstat(path)?;
        let target = if attrs.kind() == 0o120000 {
            Some(single_name(&self.request(19, raw(path), &[])?)?) // READLINK
        } else {
            None
        };
        Ok(Properties { attrs, target })
    }

    // FSETSTAT pins the change to an open handle. Never apply permissions to
    // the target of a symbolic link or to a stale mode from a previous view.
    pub fn permissions(&mut self, path: &Path, original: u32, mode: u32) -> io::Result<()> {
        if !matches!(original & 0o170000, 0o040000 | 0o100000)
            || mode > 0o7777
            || self.lstat(path)?.mode != Some(original)
        {
            return Err(ErrorKind::InvalidInput.into());
        }
        let opened = self.request(3, raw(path), &[0, 0, 0, 1, 0, 0, 0, 0])?;
        let file = handle(&opened)?;
        let stat = self.request(8, file, &[])?; // FSTAT
        if stat[0] != 105
            || Attributes::read(&mut &stat[5..])?.mode != Some(original)
            || self.lstat(path)?.mode != Some(original)
        {
            return Err(INVALID.into());
        }
        let mut attrs = 4u32.to_be_bytes().to_vec();
        attrs.extend(mode.to_be_bytes());
        self.status(10, file, &attrs)?;
        self.status(4, file, &[])
    }

    fn vacant(&mut self, path: &Path) -> io::Result<()> {
        match self.lstat(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
            Ok(_) => Err(ErrorKind::AlreadyExists.into()),
        }
    }

    pub fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        self.vacant(to)?;
        // SFTP v3 RENAME must fail on collision. Do not use posix-rename.
        self.status(18, raw(from), &encoded(to))
    }

    pub fn mkdir(&mut self, path: &Path) -> io::Result<()> {
        self.vacant(path)?;
        self.status(14, raw(path), &[0; 4])
    }

    pub fn symlink(&mut self, target: &Path, link: &Path) -> io::Result<()> {
        // OpenSSH sends the target first, then the new link path.
        self.vacant(link)?;
        self.status(20, raw(target), &encoded(link))
    }

    fn create_handle(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        // OPEN with WRITE | CREAT | EXCL. Set permissions explicitly so a
        // permissive server umask cannot expose an upload to other users.
        let mut flags = Vec::with_capacity(12);
        flags.extend((2u32 | 8 | 32).to_be_bytes());
        flags.extend(4u32.to_be_bytes()); // SSH_FILEXFER_ATTR_PERMISSIONS
        flags.extend(0o600u32.to_be_bytes());
        let reply = self.request(3, raw(path), &flags)?;
        Ok(handle(&reply)?.to_vec())
    }

    pub fn create(&mut self, path: &Path) -> io::Result<()> {
        self.vacant(path)?;
        let file = self.create_handle(path)?;
        self.status(4, &file, &[])
    }

    pub fn remove(&mut self, path: &Path, directory: bool) -> io::Result<()> {
        // REMOVE cannot delete a directory. Never upgrade a file confirmation
        // to a recursive deletion if the selection has changed on the server.
        if !directory {
            return self.status(13, raw(path), &[]);
        }
        if path.file_name().is_none() {
            return Err(ErrorKind::InvalidInput.into());
        }
        self.walk(path, None, 0, WALK_BUDGET)
    }

    // A directory download and a confirmed removal both need the hidden
    // entries. Do not resolve a child symlink into another directory.
    pub(super) fn walk(
        &mut self,
        path: &Path,
        local: Option<&Path>,
        depth: usize,
        mut budget: usize,
    ) -> io::Result<()> {
        if depth > 64 || self.lstat(path)?.kind() != 0o040000 {
            return Err(INVALID.into());
        }
        if let Some(local) = local {
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            builder.create(local)?;
        }
        // Ancestor lists stay alive during recursion. Charge them against
        // the same budget, while independent siblings can reuse the space.
        let children = self.entries(path, true, |child, attrs| {
            budget = budget
                .checked_sub(child.as_os_str().len() + size_of::<(PathBuf, bool)>())
                .ok_or(INVALID)?;
            Ok((child, attrs.kind() == 0o040000))
        })?;
        for (child, directory) in children {
            let name = child.file_name().ok_or(INVALID)?;
            let dest = local.map(|dir| dir.join(name));
            if directory {
                self.walk(&child, dest.as_deref(), depth + 1, budget)?;
            } else if let Some(dest) = dest {
                self.download_file(&child, &dest)?;
            } else {
                self.status(13, raw(&child), &[])?;
            }
        }
        if local.is_none() {
            self.status(15, raw(path), &[])?; // RMDIR
        }
        Ok(())
    }

    /// `temp` is a new name from `partial`, which holds the content until it is complete.
    pub fn upload(&mut self, local: &Path, temp: &Path, path: &Path) -> io::Result<()> {
        let mut open = fs::OpenOptions::new();
        open.read(true);
        #[cfg(unix)]
        {
            use rustix::fs::OFlags;
            use std::os::unix::fs::OpenOptionsExt;
            open.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
        }
        let mut source = open.open(local)?;
        if !source.metadata()?.is_file() {
            return Err(ErrorKind::InvalidInput.into());
        }
        self.vacant(path)?;
        // Publish only after CLOSE succeeds. A failed exclusive open must
        // never cause someone else's temporary file to be removed.
        let file = self.create_handle(temp)?;
        let result = self.write_file(&mut source, &file);
        let close = self.status(4, &file, &[]);
        let result = result.and(close).and_then(|_| self.rename(temp, path));
        if result.is_err() {
            let _ = self.status(13, raw(temp), &[]);
        }
        result
    }

    fn write_file(&mut self, source: &mut impl Read, file: &[u8]) -> io::Result<()> {
        let mut buf = vec![0; CHUNK + 12];
        let mut offset = 0u64;
        loop {
            let n = source.read(&mut buf[12..])?;
            if n == 0 {
                return Ok(());
            }
            buf[..8].copy_from_slice(&offset.to_be_bytes());
            buf[8..12].copy_from_slice(&(n as u32).to_be_bytes());
            self.status(6, file, &buf[..12 + n])?; // WRITE
            offset += n as u64;
        }
    }

    pub fn download(&mut self, path: &Path, local: &Path) -> io::Result<()> {
        if local.symlink_metadata().is_ok() {
            return Err(ErrorKind::AlreadyExists.into());
        }
        // Stage the entire result privately, including partial directory
        // trees. A failed transfer never leaves a truncated destination.
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
        let staging = builder.tempdir_in(local.parent().ok_or(INVALID)?)?;
        let temp = staging.path().join("data");
        if self.lstat(path)?.kind() == 0o040000 {
            self.walk(path, Some(&temp), 0, WALK_BUDGET)?;
        } else {
            self.download_file(path, &temp)?;
        }
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        return publish(&temp, local);
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        Err(ErrorKind::Unsupported.into())
    }

    /// The bytes at an offset, or None at the end of the file.
    fn read_chunk(&mut self, file: &[u8], offset: u64) -> io::Result<Option<Vec<u8>>> {
        let mut args = [0; 12];
        args[..8].copy_from_slice(&offset.to_be_bytes());
        args[8..].copy_from_slice(&(CHUNK as u32).to_be_bytes());
        let reply = self.request(5, file, &args)?; // READ
        if reply[0] == STATUS {
            return Ok(None);
        }
        if reply[0] != 103 {
            // DATA
            return Err(INVALID.into());
        }
        let data = string(&mut &reply[5..])?;
        if data.is_empty() || data.len() > CHUNK {
            return Err(INVALID.into());
        }
        Ok(Some(data.to_vec()))
    }

    // Opening a pipe can block the server and a device can have side effects.
    // Links are followed: editing one changes the file that it points to.
    fn open_regular(&mut self, path: &Path, flags: u32) -> io::Result<Vec<u8>> {
        let stat = self.request(17, raw(path), &[])?; // STAT
        if stat[0] != 105 {
            return Err(INVALID.into());
        }
        if Attributes::read(&mut &stat[5..])?.kind() != 0o100000 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let mut args = flags.to_be_bytes().to_vec();
        args.extend([0; 4]);
        let reply = self.request(3, raw(path), &args)?; // OPEN
        Ok(handle(&reply)?.to_vec())
    }

    fn read_up_to(&mut self, file: &[u8], limit: usize) -> io::Result<Vec<u8>> {
        let mut content = Vec::new();
        while content.len() < limit
            && let Some(data) = self.read_chunk(file, content.len() as u64)?
        {
            content.extend(data);
        }
        content.truncate(limit);
        Ok(content)
    }

    /// The start of a file, at most `limit` bytes.
    pub fn read(&mut self, path: &Path, limit: usize) -> io::Result<Vec<u8>> {
        let file = self.open_regular(path, 1)?;
        let content = self.read_up_to(&file, limit)?;
        self.status(4, &file, &[])?;
        Ok(content)
    }

    /// Write new content in place, which keeps the owner, permissions and
    /// links. Returns false without writing if the file is not `expected`.
    pub fn replace(
        &mut self,
        path: &Path,
        expected: Option<&[u8]>,
        content: &[u8],
    ) -> io::Result<bool> {
        let file = self.open_regular(path, if expected.is_some() { 1 | 2 } else { 2 })?;
        if let Some(expected) = expected
            && self.read_up_to(&file, expected.len() + 1)? != expected
        {
            self.status(4, &file, &[])?;
            return Ok(false);
        }
        self.write_file(&mut &content[..], &file)?;
        // Shorten the file last, so a failed write never leaves it empty.
        let mut attrs = 1u32.to_be_bytes().to_vec(); // SSH_FILEXFER_ATTR_SIZE
        attrs.extend((content.len() as u64).to_be_bytes());
        self.status(10, &file, &attrs)?; // FSETSTAT
        self.status(4, &file, &[])?;
        Ok(true)
    }

    fn download_file(&mut self, path: &Path, temp: &Path) -> io::Result<()> {
        let attrs = self.lstat(path)?;
        if attrs.kind() != 0o100000 {
            return Err(ErrorKind::Unsupported.into());
        }
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut dest = options.open(temp)?;
        let reply = self.request(3, raw(path), &[0, 0, 0, 1, 0, 0, 0, 0])?; // OPEN READ
        let file = handle(&reply)?;
        // A log can grow during the download. Take what it held at the start.
        // Files in /proc report no size, so read those to the end.
        let size = attrs.size.filter(|n| *n > 0);
        let mut offset = 0u64;
        while size.is_none_or(|n| offset < n)
            && let Some(mut data) = self.read_chunk(file, offset)?
        {
            if let Some(n) = size {
                data.truncate(usize::try_from(n - offset).unwrap_or(usize::MAX));
            }
            offset += data.len() as u64;
            dest.write_all(&data)?;
        }
        self.status(4, file, &[])?;
        if size.is_some_and(|n| n != offset) {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    }
}
