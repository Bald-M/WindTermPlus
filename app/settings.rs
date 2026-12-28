mod interface;
use crate::connection::{Protocol, Server, SessionOptions, Shell, TerminalOptions};
use crate::language::UiError;
pub use interface::{Interface, TabAction, TabNumbers};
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
    BlackAndWhite,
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

/// Reusable connection properties. A template cannot carry a destination,
/// user name, label or group from an open or saved session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionDefaults {
    pub protocol: Protocol,
    pub ssh: Box<SessionOptions>,
    pub identity: String,
    pub description: String,
    pub local: TerminalOptions,
}

impl SessionDefaults {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn draft(&self) -> Server {
        Server {
            protocol: self.protocol,
            identity: self.identity.clone(),
            options: self.ssh.clone(),
            description: self.description.clone(),
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub language: crate::Language,
    pub interface: Interface,
    #[serde(skip_serializing_if = "SessionDefaults::is_empty")]
    pub session_defaults: Box<SessionDefaults>,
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
    pub ai: crate::ai::AiSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: crate::Language::default(),
            interface: Interface::default(),
            session_defaults: Box::default(),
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
            ai: crate::ai::AiSettings::default(),
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
        // The portable packages ship this marker beside the executable.
        if let Ok(exe) = std::env::current_exe()
            && let Some(path) = portable_path(&exe)
        {
            return Some(path);
        }
        dirs::config_dir().map(|base| base.join("WindTermPlus/settings.json"))
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let lang = crate::Language::default();
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(crate::language::local_format!(
                    lang,
                    "Cannot read settings · {e}",
                    "无法读取设置 · {e}"
                ));
            }
        };
        let mut config: Self = serde_json::from_slice(&bytes).map_err(|e| {
            crate::language::local_format!(
                lang,
                "Invalid settings file · {e}",
                "配置文件格式有误 · {e}"
            )
        })?;
        config.interface.normalize();
        config.ai.normalize();
        config.font_size = config.font_size.clamp(10., 32.);
        config.scrollback = config.scrollback.clamp(100, 100_000);
        Ok(config)
    }

    /// Applies the changes made to the sessions since `previous` to `stored`.
    pub(crate) fn merge_servers(&mut self, previous: &Self, stored: Vec<Server>) {
        if stored == previous.servers {
            return;
        }
        let (old, new) = (&previous.servers, &self.servers);
        let kept = |server: &Server| !old.contains(server) || new.contains(server);
        let mut servers: Vec<_> = stored.into_iter().filter(kept).collect();
        for server in new {
            if !old.contains(server) && !servers.contains(server) {
                servers.push(server.clone());
            }
        }
        self.servers = servers;
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let lang = self.language;
        with_write_lock(path, unsaved_settings, || {
            let bytes =
                serde_json::to_vec_pretty(self).map_err(|e| unsaved_settings().with_detail(e))?;
            save_private(path, &bytes).map_err(|e| unsaved_settings().with_detail(e))
        })
        .map_err(|e| e.text(lang))
    }

    // A quick-bar toggle must not rewrite connection profiles from an older
    // in-memory snapshot, or drop fields only understood by another build.
    pub(crate) fn save_command_options(&self, path: &Path, previous: &Self) -> Result<(), UiError> {
        with_write_lock(path, unsaved_settings, || {
            let mut settings: serde_json::Map<_, _> = match fs::read(path) {
                Ok(bytes) => {
                    let invalid = |e: serde_json::Error| {
                        UiError::new(
                            "Invalid settings file. The original was kept",
                            "配置文件格式有误，已保留原文件",
                        )
                        .with_detail(e)
                    };
                    serde_json::from_slice::<Self>(&bytes).map_err(invalid)?;
                    serde_json::from_slice(&bytes).map_err(invalid)?
                }
                Err(e) if e.kind() == ErrorKind::NotFound => serde_json::Map::new(),
                Err(e) => {
                    return Err(UiError::new("Cannot read settings", "无法读取设置").with_detail(e));
                }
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
            let bytes = serde_json::to_vec_pretty(&settings)
                .map_err(|e| unsaved_settings().with_detail(e))?;
            save_private(path, &bytes).map_err(|e| unsaved_settings().with_detail(e))
        })
    }
}

fn portable_path(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    dir.join("portable.txt")
        .is_file()
        .then(|| dir.join("data/settings.json"))
}

fn unsaved_settings() -> UiError {
    UiError::new("Cannot save settings", "无法保存设置")
}

// Atomic replacement changes the data file's inode. Use a stable sibling
// to protect the entire read/modify/write operation across app instances.
pub(crate) fn with_write_lock<T>(
    path: &Path,
    failed: impl Fn() -> UiError,
    update: impl FnOnce() -> Result<T, UiError>,
) -> Result<T, UiError> {
    let parent = path.parent().ok_or_else(&failed)?;
    fs::create_dir_all(parent).map_err(|e| failed().with_detail(e))?;
    #[cfg(unix)]
    let lock = {
        use rustix::fs::{FlockOperation, Mode, OFlags, flock, open};
        let lock = open(
            path.with_extension("lock"),
            OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|e| failed().with_detail(e))?;
        flock(&lock, FlockOperation::NonBlockingLockExclusive)
            .map_err(|e| failed().with_detail(e))?;
        lock
    };
    // Denying every share mode makes a second open fail until this handle closes.
    #[cfg(windows)]
    let _lock = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(path.with_extension("lock"))
            .map_err(|e| failed().with_detail(e))?
    };
    let result = update();
    // A concurrently spawned PTY can briefly inherit the descriptor before exec.
    #[cfg(unix)]
    let _ = rustix::fs::flock(&lock, rustix::fs::FlockOperation::Unlock);
    result
}

pub(crate) fn save_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().ok_or(ErrorKind::NotFound)?;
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
    fn sessions_of_another_window_survive_a_save() {
        let named = |name: &str| Server {
            name: name.into(),
            ..Default::default()
        };
        let before = Settings {
            servers: vec![named("a"), named("b")],
            ..Default::default()
        };
        let mut next = before.clone();
        next.servers = vec![named("b"), named("mine")];
        next.merge_servers(&before, vec![named("a"), named("b"), named("theirs")]);
        let names: Vec<_> = next.servers.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["b", "theirs", "mine"]);
    }

    #[test]
    fn new_and_existing_profiles_default_to_english_and_remember_chinese() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let locale = |s: &Settings| serde_json::to_value(s).unwrap()["language"].clone();
        assert_eq!(locale(&Settings::read(&path).unwrap()), "English");
        fs::write(
            &path,
            r#"{"font_size":15,"servers":[{"name":"会话","host":"test.invalid"}]}"#,
        )
        .unwrap();
        let old = Settings::read(&path).unwrap();
        assert_eq!(locale(&old), "English");
        assert_eq!(old.font_size, 15.);
        let mut json = serde_json::to_value(old).unwrap();
        json["language"] = "SimplifiedChinese".into();
        let chinese: Settings = serde_json::from_value(json).unwrap();
        chinese.save(&path).unwrap();
        let saved = Settings::read(&path).unwrap();
        assert_eq!(locale(&saved), "SimplifiedChinese");
        assert_eq!(saved.servers[0].label(), "会话");
    }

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
    fn only_a_marker_beside_the_executable_selects_portable_storage() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("windterm-plus");
        assert_eq!(portable_path(&exe), None);
        fs::write(dir.path().join("portable.txt"), "").unwrap();
        let path = portable_path(&exe).unwrap();
        assert_eq!(path, dir.path().join("data/settings.json"));
        Settings::default().save(&path).unwrap();
        assert!(path.is_file());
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

    #[cfg(windows)]
    #[test]
    fn windows_settings_have_a_single_writer() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let failed = || UiError::new("busy", "busy");
        with_write_lock(&path, failed, || {
            assert!(Settings::default().save(&path).is_err());
            Ok(())
        })
        .unwrap();
        Settings::default().save(&path).unwrap();
        // Replacing an existing file must work too.
        Settings::default().save(&path).unwrap();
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
