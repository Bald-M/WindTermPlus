mod interface;
use crate::connection::{Protocol, Server, SessionOptions, Shell, TerminalOptions};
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
        }
    }
}

impl Settings {
    pub fn path() -> Option<PathBuf> {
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
        config.font_size = config.font_size.clamp(10., 32.);
        config.scrollback = config.scrollback.clamp(100, 100_000);
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let lang = self.language;
        let parent = path.parent().ok_or(lang.pick(
            "Unable to locate the settings directory.",
            "找不到配置文件目录",
        ))?;
        let error = |e: std::io::Error| {
            crate::language::local_format!(lang, "Cannot save settings · {e}", "无法保存设置 · {e}")
        };
        fs::create_dir_all(parent).map_err(error)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(error)?;
        temp.write_all(&bytes).map_err(error)?;
        temp.as_file().sync_all().map_err(error)?;
        temp.persist(path).map_err(|e| error(e.error))?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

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
    fn invalid_preferences_are_not_silently_treated_as_defaults() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        std::fs::write(&path, "{bad").unwrap();
        assert!(Settings::read(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{bad");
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
