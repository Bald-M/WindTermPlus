use crate::connection::{Server, Shell};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Cursor {
    Bar,
    #[default]
    Block,
    Underline,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub font_size: f32,
    pub cursor: Cursor,
    pub blink: bool,
    pub shell: Shell,
    pub start_dir: String,
    pub scrollback: usize,
    pub servers: Vec<Server>,
    pub paste_to_command_bar: bool,
    pub private_commands: bool,
    pub save_command_history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            font_size: 13.0,
            cursor: Cursor::Block,
            blink: false,
            shell: Shell::Login,
            start_dir: String::new(),
            scrollback: 10_000,
            servers: Vec::new(),
            paste_to_command_bar: false,
            private_commands: false,
            save_command_history: false,
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|base| base.join("WindTermPlus/settings.json"))
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("无法读取设置 · {e}")),
        };
        let mut config: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("配置文件格式有误 · {e}"))?;
        config.font_size = config.font_size.clamp(10., 32.);
        config.scrollback = config.scrollback.clamp(100, 100_000);
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        with_write_lock(path, "设置", || {
            let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
            save_private(path, &bytes).map_err(|e| format!("无法保存设置 · {e}"))
        })
    }

    // A quick-bar toggle must not rewrite connection profiles from an older
    // in-memory snapshot, or drop fields only understood by another build.
    pub(crate) fn save_command_options(&self, path: &Path, previous: &Self) -> Result<(), String> {
        with_write_lock(path, "设置", || {
            let mut settings: serde_json::Map<_, _> = match fs::read(path) {
                Ok(bytes) => {
                    let invalid =
                        |e: serde_json::Error| format!("配置文件格式有误，已保留原文件 · {e}");
                    serde_json::from_slice::<Self>(&bytes).map_err(invalid)?;
                    serde_json::from_slice(&bytes).map_err(invalid)?
                }
                Err(e) if e.kind() == ErrorKind::NotFound => serde_json::Map::new(),
                Err(e) => return Err(format!("无法读取设置 · {e}")),
            };
            for (key, before, after) in [
                (
                    "paste_to_command_bar",
                    previous.paste_to_command_bar,
                    self.paste_to_command_bar,
                ),
                (
                    "private_commands",
                    previous.private_commands,
                    self.private_commands,
                ),
                (
                    "save_command_history",
                    previous.save_command_history,
                    self.save_command_history,
                ),
            ] {
                if before != after {
                    settings.insert(key.to_owned(), after.into());
                }
            }
            let bytes = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
            save_private(path, &bytes).map_err(|e| format!("无法保存设置 · {e}"))
        })
    }
}

// Atomic replacement changes the data file's inode. Use a stable sibling
// to protect the entire read/modify/write operation across app instances.
pub(crate) fn with_write_lock<T>(
    path: &Path,
    name: &str,
    update: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let parent = path.parent().ok_or("找不到配置文件目录")?;
    fs::create_dir_all(parent).map_err(|e| format!("无法创建{name}目录 · {e}"))?;
    #[cfg(unix)]
    let lock = {
        use rustix::fs::{FlockOperation, Mode, OFlags, flock, open};
        let lock = open(
            path.with_extension("lock"),
            OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|e| format!("无法打开{name}锁 · {e}"))?;
        flock(&lock, FlockOperation::NonBlockingLockExclusive)
            .map_err(|e| format!("{name}未更新，无法获取写入锁 · {e}"))?;
        lock
    };
    let result = update();
    // A concurrently spawned PTY can briefly inherit the descriptor before exec.
    #[cfg(unix)]
    let _ = rustix::fs::flock(&lock, rustix::fs::FlockOperation::Unlock);
    result
}

pub(crate) fn save_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("找不到配置文件目录"))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_without_terminal_output_or_credentials() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("subdir/settings.json");
        let mut saved = Settings::read(&path).unwrap();
        assert!(!path.exists());
        saved.font_size = 17.0;
        saved.servers.push(Server {
            name: "工作".into(),
            host: "office".into(),
            ..Default::default()
        });
        saved.save(&path).unwrap();
        assert_eq!(Settings::read(&path).unwrap(), saved);
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(!json.contains("password") && !json.contains("scrollback_text"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o077,
                0
            );
        }
    }

    #[test]
    fn session_metadata_survives_editing_without_changing_the_client_arguments() {
        let server: Server = serde_json::from_str(
            r#"{"host":"dev.test","group":"  部门  ","description":"  测试机  "}"#,
        )
        .unwrap();
        let edited = server.trimmed();
        let json = serde_json::to_value(&edited).unwrap();
        assert_eq!(json["group"], "部门");
        assert_eq!(json["description"], "测试机");
        assert_eq!(edited.args(edited.protocol).unwrap(), ["--", "dev.test"]);
    }

    #[test]
    fn invalid_preferences_are_not_silently_treated_as_defaults() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        std::fs::write(&path, "{bad").unwrap();
        assert!(Settings::read(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{bad");
    }

    #[test]
    fn toggling_command_options_preserves_invalid_profile_types() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let invalid = br#"{"servers":"bad"}"#;
        fs::write(&path, invalid).unwrap();
        let next = Settings {
            private_commands: true,
            ..Settings::default()
        };
        assert!(
            next.save_command_options(&path, &Settings::default())
                .is_err()
        );
        assert_eq!(fs::read(path).unwrap(), invalid);
    }

    #[cfg(unix)]
    #[test]
    fn command_options_and_profile_changes_share_one_write_lock() {
        use rustix::fs::{FlockOperation, flock};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let original = Settings {
            servers: vec![Server {
                host: "old.invalid".into(),
                ..Default::default()
            }],
            ..Settings::default()
        };
        original.save(&path).unwrap();
        let mut next = original.clone();
        next.private_commands = true;
        let lock = fs::File::create(path.with_extension("lock")).unwrap();
        flock(&lock, FlockOperation::NonBlockingLockExclusive).unwrap();
        assert!(next.save_command_options(&path, &original).is_err());
        assert!(Settings::default().save(&path).is_err());
        assert_eq!(Settings::read(&path).unwrap(), original);
        flock(&lock, FlockOperation::Unlock).unwrap();
        Settings::default().save(&path).unwrap();
        next.save_command_options(&path, &original).unwrap();
        let saved = Settings::read(&path).unwrap();
        assert!(saved.private_commands && saved.servers.is_empty());
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn sftp_profiles_keep_their_default_protocol_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("settings.json");
        fs::write(&path,r#"{"servers":[{"protocol":"Sftp","host":"files.example.test"},{"host":"shell.example.test"}]}"#).unwrap();
        Settings::read(&path).unwrap().save(&path).unwrap();
        let stored: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(stored["servers"][0]["protocol"], "Sftp");
        assert_eq!(stored["servers"][1]["protocol"], "Ssh");
    }
}
