//! Prefix matches from commands the user already ran on this machine.
use super::safety;
use std::{
    collections::HashSet,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_COMMAND: usize = 1024;
pub(crate) const MAX_CANDIDATES: usize = 8;

/// Whether a command may be kept for predictions at all.
pub(crate) fn keep(command: &str) -> bool {
    !command.is_empty()
        && command.len() <= MAX_COMMAND
        // Shells treat a leading space as "do not remember this".
        && !command.starts_with(char::is_whitespace)
        && !command.chars().any(safety::is_hidden)
        && !safety::sensitive(command)
}

/// Complete commands that extend `prefix`, in the order of the sources.
pub(crate) fn search<'a>(prefix: &str, sources: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    if prefix.trim().is_empty() || prefix.starts_with(char::is_whitespace) {
        return found;
    }
    for command in sources {
        let command = command.trim_end();
        if command.len() > prefix.len()
            && command.starts_with(prefix)
            && keep(command)
            && seen.insert(command)
        {
            found.push(command.to_owned());
            if found.len() == MAX_CANDIDATES {
                break;
            }
        }
    }
    found
}

pub(crate) fn file(shell: &str, home: &Path) -> Option<PathBuf> {
    Some(home.join(match shell {
        "zsh" => ".zsh_history",
        "bash" => ".bash_history",
        _ => return None,
    }))
}

/// Read a shell's history, most recent first.
pub(crate) fn read(path: &Path) -> Vec<String> {
    let tail = || -> std::io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let meta = file.metadata()?;
        if !meta.is_file() {
            return Ok(Vec::new());
        }
        let skip = meta.len().saturating_sub(MAX_FILE);
        file.seek(SeekFrom::Start(skip))?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE).read_to_end(&mut bytes)?;
        if skip > 0 {
            // Drop the partial first line.
            let first = bytes.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1);
            bytes.drain(..first);
        }
        Ok(bytes)
    };
    let bytes = tail().unwrap_or_default();
    let mut commands = Vec::new();
    let mut continued = false;
    for line in bytes.split(|b| *b == b'\n') {
        // zsh writes a multi-line command with escaped line breaks. Skip all of it.
        let part = std::mem::replace(&mut continued, line.ends_with(b"\\")) || continued;
        if part {
            continue;
        }
        let mut text = Vec::with_capacity(line.len());
        let mut rest = line.iter();
        while let Some(&b) = rest.next() {
            // zsh escapes some bytes of UTF-8 text as Meta (0x83), byte ^ 32.
            match b {
                0x83 => text.extend(rest.next().map(|b| b ^ 32)),
                _ => text.push(b),
            }
        }
        let Ok(text) = String::from_utf8(text) else {
            continue;
        };
        let command = text
            .strip_prefix(": ")
            .and_then(|s| s.split_once(';'))
            .filter(|(stamp, _)| stamp.bytes().all(|b| b.is_ascii_digit() || b == b':'))
            .map_or(text.as_str(), |(_, command)| command);
        // bash writes timestamps as separate comment lines.
        if !command.starts_with('#') && keep(command) {
            commands.push(command.to_owned());
        }
    }
    commands.reverse();
    let mut seen = HashSet::new();
    commands.retain(|c| seen.insert(c.clone()));
    commands
}
