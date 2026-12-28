use super::*;
use crate::language::UiError;
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

const MAX_ENTRIES: usize = 99_999;
const MAX_BYTES: usize = 16 * 1024;
const MAX_FILE: usize = 32 * 1024 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::ui) enum Scope {
    Local(Shell),
    Remote {
        protocol: Protocol,
        host: String,
        user: String,
        port: String,
    },
}

impl From<&Target> for Scope {
    fn from(target: &Target) -> Self {
        match target {
            Target::Local(shell, ..) => Self::Local(*shell),
            Target::Remote(protocol, server) => Self::Remote {
                protocol: *protocol,
                host: server.host.clone(),
                user: server.user.clone(),
                port: server.port.clone(),
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Entry {
    scope: Scope,
    text: String,
    /// Seconds since the epoch. Entries from earlier versions have no time.
    #[serde(default)]
    time: u64,
}

/// How long and how many commands are kept.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub days: u16,
    pub size: usize,
}

impl From<&crate::Interface> for Limits {
    fn from(cfg: &crate::Interface) -> Self {
        Self {
            days: cfg.history_days,
            size: cfg.history_size,
        }
    }
}

impl Limits {
    fn apply(self, entries: &mut Vec<Entry>, now: u64) {
        for entry in entries.iter_mut().filter(|e| e.time == 0) {
            entry.time = now;
        }
        let oldest = self.oldest(now);
        entries.retain(|e| e.time >= oldest);
        entries.truncate(self.size);
    }

    fn oldest(self, now: u64) -> u64 {
        match self.days {
            0 => 0,
            days => now.saturating_sub(u64::from(days) * 24 * 60 * 60),
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| t.as_secs())
}

#[derive(Default)]
pub(super) struct History {
    entries: Vec<Entry>,
    path: Option<PathBuf>,
}

fn unsaved() -> UiError {
    UiError::new("Cannot save command history", "无法保存命令历史")
}

impl History {
    pub fn open(settings: Option<&Path>) -> Result<Self, UiError> {
        let path = Self::file(settings.ok_or(UiError::new(
            "No settings directory is available",
            "没有可用的配置目录",
        ))?);
        let entries = Self::read(&path)?;
        Ok(Self {
            entries,
            path: Some(path),
        })
    }

    fn file(settings: &Path) -> PathBuf {
        settings.with_file_name("command-history.json")
    }

    /// Whether a file with any command is on this computer. An empty list has two bytes.
    pub fn exists(settings: &Path) -> bool {
        fs::metadata(Self::file(settings)).is_ok_and(|file| file.len() > 2)
    }

    fn read(path: &Path) -> Result<Vec<Entry>, UiError> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(
                    UiError::new("Cannot read command history", "无法读取命令历史").with_detail(e),
                );
            }
        };
        if !metadata.is_file() || metadata.len() > MAX_FILE as u64 {
            return Err(UiError::new(
                "Unexpected command history file. The original was kept",
                "命令历史文件异常，已保留原文件",
            ));
        }
        let bytes = fs::read(path).map_err(|e| {
            UiError::new("Cannot read command history", "无法读取命令历史").with_detail(e)
        })?;
        let entries: Vec<Entry> = serde_json::from_slice(&bytes).map_err(|_| {
            UiError::new(
                "Damaged command history file. The original was kept",
                "命令历史文件损坏，已保留原文件",
            )
        })?;
        if entries.len() > MAX_ENTRIES || entries.iter().any(|e| e.text.len() > MAX_BYTES) {
            return Err(UiError::new(
                "Command history exceeds its limits. The original was kept",
                "命令历史超出限制，已保留原文件",
            ));
        }
        Ok(entries)
    }

    pub fn list<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a str> {
        self.entries
            .iter()
            .filter(move |e| e.scope == *scope)
            .map(|e| e.text.as_str())
    }

    pub fn record(&mut self, scope: Scope, text: String, limits: Limits) -> Result<(), UiError> {
        if text.len() > MAX_BYTES {
            return Err(UiError::new(
                "Sent, but commands over 16 KiB are not recorded",
                "命令超过 16 KiB，已发送但不记录历史",
            ));
        }
        self.change(|entries| {
            entries.retain(|e| e.scope != scope || e.text != text);
            let time = now();
            entries.insert(0, Entry { scope, text, time });
            limits.apply(entries, time);
        })
    }

    pub fn remove(&mut self, scope: &Scope, text: Option<&str>) -> Result<(), UiError> {
        self.change(|entries| {
            entries.retain(|e| e.scope != *scope || text.is_some_and(|t| t != e.text));
        })
    }

    /// Drop what the limits no longer allow, without writing when nothing changes.
    pub fn trim(&mut self, limits: Limits) -> Result<(), UiError> {
        let now = now();
        let oldest = limits.oldest(now);
        let kept = |e: &Entry| e.time != 0 && e.time >= oldest;
        if self.entries.len() <= limits.size && self.entries.iter().all(kept) {
            return Ok(());
        }
        self.change(|entries| limits.apply(entries, now))
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) -> Result<(), UiError> {
        self.change(Vec::clear)
    }

    fn change(&mut self, update: impl FnOnce(&mut Vec<Entry>)) -> Result<(), UiError> {
        if let Some(path) = &self.path {
            self.entries = crate::settings::with_write_lock(path, unsaved, || {
                let mut entries = Self::read(path)?;
                update(&mut entries);
                let encode =
                    |list: &[Entry]| serde_json::to_vec(list).map_err(|e| unsaved().with_detail(e));
                let mut bytes = encode(&entries)?;
                // A larger file would be refused the next time. Drop the oldest commands.
                while bytes.len() > MAX_FILE {
                    entries.truncate(entries.len() * 9 / 10);
                    bytes = encode(&entries)?;
                }
                crate::settings::save_private(path, &bytes)
                    .map_err(|e| unsaved().with_detail(e))?;
                Ok(entries)
            })?;
        } else {
            update(&mut self.entries);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        days: 30,
        size: 500,
    };

    #[test]
    fn old_and_surplus_commands_expire_but_undated_ones_start_counting_now() {
        const DAY: u64 = 24 * 60 * 60;
        let now = 100 * DAY;
        let entry = |text: &str, time| Entry {
            scope: Scope::Local(Shell::Sh),
            text: text.into(),
            time,
        };
        let list = || {
            vec![
                entry("new", now - DAY),
                entry("undated", 0),
                entry("old", now - 31 * DAY),
            ]
        };
        let kept = |limits: Limits| {
            let mut entries = list();
            limits.apply(&mut entries, now);
            entries.into_iter().map(|e| e.text).collect::<Vec<_>>()
        };
        assert_eq!(kept(LIMITS), ["new", "undated"]);
        assert_eq!(
            kept(Limits { days: 0, size: 500 }),
            ["new", "undated", "old"]
        );
        assert_eq!(kept(Limits { days: 0, size: 1 }), ["new"]);
    }

    fn remote(protocol: Protocol, host: &str, user: &str, port: &str) -> Scope {
        Scope::from(&Target::Remote(
            protocol,
            Server {
                name: "same label".into(),
                host: host.into(),
                user: user.into(),
                port: port.into(),
                identity: "not-in-history".into(),
                ..Server::default()
            },
        ))
    }

    #[test]
    fn shared_labels_do_not_mix_users_hosts_protocols_or_ports() {
        let mut history = History::default();
        let a = remote(Protocol::Ssh, "dev", "user", "22");
        let b = remote(Protocol::Ssh, "dev", "other", "22");
        history.record(a.clone(), "one".into(), LIMITS).unwrap();
        history.record(b.clone(), "one".into(), LIMITS).unwrap();
        history.record(a.clone(), "two".into(), LIMITS).unwrap();
        history.record(a.clone(), "one".into(), LIMITS).unwrap();
        assert_eq!(history.list(&a).collect::<Vec<_>>(), ["one", "two"]);
        assert!(
            !serde_json::to_string(&history.entries)
                .unwrap()
                .contains("not-in-history")
        );
        for scope in [
            remote(Protocol::Ssh, "dev", "user", "2222"),
            remote(Protocol::Ssh, "test", "user", "22"),
            remote(Protocol::Sftp, "dev", "user", "22"),
            Scope::Local(Shell::Sh),
        ] {
            assert!(history.list(&scope).next().is_none());
        }
        history.remove(&a, Some("one")).unwrap();
        assert_eq!(history.list(&a).collect::<Vec<_>>(), ["two"]);
        history.remove(&a, None).unwrap();
        assert!(history.list(&a).next().is_none());
        assert_eq!(history.list(&b).collect::<Vec<_>>(), ["one"]);
    }

    #[test]
    fn malformed_existing_data_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let path = dir.path().join("command-history.json");
        let mut history = History::open(Some(&settings)).unwrap();
        fs::write(&path, "bad").unwrap();
        assert!(
            history
                .record(Scope::Local(Shell::Sh), "new".into(), LIMITS)
                .is_err()
        );
        assert!(History::open(Some(&settings)).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "bad");
    }

    #[cfg(unix)]
    #[test]
    fn history_refuses_links_to_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("other.json");
        fs::write(&source, "[]").unwrap();
        std::os::unix::fs::symlink(&source, dir.path().join("command-history.json")).unwrap();
        assert!(History::open(Some(&dir.path().join("settings.json"))).is_err());
    }

    #[test]
    fn stores_bounded_recent_commands() {
        let mut history = History::default();
        let scope = Scope::Local(Shell::Bash);
        for i in 0..501 {
            history
                .record(scope.clone(), i.to_string(), LIMITS)
                .unwrap();
        }
        assert!(
            history
                .record(scope.clone(), "a".repeat(16 * 1024 + 1), LIMITS)
                .is_err()
        );
        assert_eq!(history.list(&scope).next(), Some("500"));
        assert_eq!(history.list(&scope).last(), Some("1"));
    }

    #[cfg(unix)]
    #[test]
    fn overlapping_writers_cannot_restore_deleted_entries() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let mut first = History::open(Some(&settings)).unwrap();
        let scope = Scope::Local(Shell::Sh);
        first
            .record(scope.clone(), "delete me".into(), LIMITS)
            .unwrap();
        let mut second = History::open(Some(&settings)).unwrap();
        first
            .change(|entries| {
                entries.clear();
                assert!(
                    second
                        .record(scope.clone(), "keep me".into(), LIMITS)
                        .is_err()
                );
            })
            .unwrap();
        second
            .record(scope.clone(), "keep me".into(), LIMITS)
            .unwrap();
        let latest = History::open(Some(&settings)).unwrap();
        assert_eq!(latest.list(&scope).collect::<Vec<_>>(), ["keep me"]);
    }
}
