use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

const MAX_ENTRIES: usize = 500;
const MAX_BYTES: usize = 16 * 1024;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Scope {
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
            Target::Local(shell, _) => Self::Local(*shell),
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
}

#[derive(Default)]
pub(super) struct History {
    entries: Vec<Entry>,
    path: Option<PathBuf>,
}

impl History {
    pub fn open(settings: Option<&Path>) -> Result<Self, String> {
        let path = settings
            .ok_or("没有可用的配置目录")?
            .with_file_name("command-history.json");
        let entries = Self::read(&path)?;
        Ok(Self {
            entries,
            path: Some(path),
        })
    }

    fn read(path: &Path) -> Result<Vec<Entry>, String> {
        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("无法读取命令历史 · {e}")),
        };
        if !metadata.is_file() || metadata.len() > 32 * 1024 * 1024 {
            return Err("命令历史文件异常，已保留原文件".into());
        }
        let bytes = fs::read(path).map_err(|e| format!("无法读取命令历史 · {e}"))?;
        let entries: Vec<Entry> =
            serde_json::from_slice(&bytes).map_err(|_| "命令历史文件损坏，已保留原文件")?;
        if entries.len() > MAX_ENTRIES || entries.iter().any(|e| e.text.len() > MAX_BYTES) {
            return Err("命令历史超出限制，已保留原文件".into());
        }
        Ok(entries)
    }

    pub fn list<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a str> {
        self.entries
            .iter()
            .filter(move |e| e.scope == *scope)
            .map(|e| e.text.as_str())
    }

    pub fn record(&mut self, scope: Scope, text: String) -> Result<(), String> {
        if text.len() > MAX_BYTES {
            return Err("命令超过 16 KiB，已发送但不记录历史".into());
        }
        self.change(|entries| {
            entries.retain(|e| e.scope != scope || e.text != text);
            entries.insert(0, Entry { scope, text });
            entries.truncate(MAX_ENTRIES);
        })
    }

    pub fn remove(&mut self, scope: &Scope, text: Option<&str>) -> Result<(), String> {
        self.change(|entries| {
            entries.retain(|e| e.scope != *scope || text.is_some_and(|t| t != e.text));
        })
    }

    fn change(&mut self, update: impl FnOnce(&mut Vec<Entry>)) -> Result<(), String> {
        if let Some(path) = &self.path {
            // Lock a stable sibling: atomic replacement changes the history file's inode.
            #[cfg(unix)]
            let lock = {
                use rustix::fs::{FlockOperation, Mode, OFlags, flock, open};
                let lock = open(
                    path.with_extension("lock"),
                    OFlags::CREATE
                        | OFlags::WRONLY
                        | OFlags::CLOEXEC
                        | OFlags::NOFOLLOW
                        | OFlags::NONBLOCK,
                    Mode::RUSR | Mode::WUSR,
                )
                .map_err(|e| format!("无法打开命令历史锁 · {e}"))?;
                flock(&lock, FlockOperation::NonBlockingLockExclusive)
                    .map_err(|e| format!("命令历史未更新，无法获取写入锁 · {e}"))?;
                lock
            };
            let mut entries = Self::read(path)?;
            update(&mut entries);
            let bytes = serde_json::to_vec(&entries).map_err(|e| e.to_string())?;
            crate::settings::save_private(path, &bytes)
                .map_err(|e| format!("无法保存命令历史 · {e}"))?;
            // A concurrently spawned PTY can briefly inherit the descriptor before exec.
            #[cfg(unix)]
            let _ = rustix::fs::flock(&lock, rustix::fs::FlockOperation::Unlock);
            self.entries = entries;
        } else {
            update(&mut self.entries);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        history.record(a.clone(), "one".into()).unwrap();
        history.record(b.clone(), "one".into()).unwrap();
        history.record(a.clone(), "two".into()).unwrap();
        history.record(a.clone(), "one".into()).unwrap();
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
                .record(Scope::Local(Shell::Sh), "new".into())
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
            history.record(scope.clone(), i.to_string()).unwrap();
        }
        assert!(
            history
                .record(scope.clone(), "a".repeat(16 * 1024 + 1))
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
        first.record(scope.clone(), "delete me".into()).unwrap();
        let mut second = History::open(Some(&settings)).unwrap();
        first
            .change(|entries| {
                entries.clear();
                assert!(second.record(scope.clone(), "keep me".into()).is_err());
            })
            .unwrap();
        second.record(scope.clone(), "keep me".into()).unwrap();
        let latest = History::open(Some(&settings)).unwrap();
        assert_eq!(latest.list(&scope).collect::<Vec<_>>(), ["keep me"]);
    }
}
