mod engines;
mod interface;
use crate::connection::{Protocol, Server, SessionOptions, Shell, TerminalOptions};
use crate::language::UiError;
pub use engines::SearchEngine;
pub use interface::{
    Elide, Interface, MarkerStyle, NextTab, RightClick, TabAction, TabNumbers, TerminalFont,
};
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
    Rectangle,
    Underline,
}

/// Fields written by another version. They are kept when the file is saved.
pub type Unknown = serde_json::Map<String, serde_json::Value>;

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
    #[serde(flatten)]
    pub other: Unknown,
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
    pub search_engines: Vec<SearchEngine>,
    pub paste_to_command_bar: bool,
    pub private_commands: bool,
    pub save_command_history: bool,
    /// Overrides only. An empty value disables a built-in shortcut.
    pub shortcuts: std::collections::BTreeMap<String, String>,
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
            search_engines: SearchEngine::defaults(),
            paste_to_command_bar: false,
            private_commands: false,
            save_command_history: false,
            shortcuts: Default::default(),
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
        let mut config = Self::parse(&bytes).map_err(|e| {
            crate::language::local_format!(
                lang,
                "Invalid settings file · {e}",
                "配置文件格式有误 · {e}"
            )
        })?;
        config.interface.normalize();
        config.search_engines.truncate(SearchEngine::MAX);
        config.ai.normalize();
        config.font_size = config.font_size.clamp(6., 72.);
        config.scrollback = config.scrollback.clamp(100, 100_000);
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let lang = self.language;
        with_write_lock(path, unsaved_settings, || {
            let bytes =
                serde_json::to_vec_pretty(self).map_err(|e| unsaved_settings().with_detail(e))?;
            save_linked(path, &bytes).map_err(|e| unsaved_settings().with_detail(e))
        })
        .map_err(|e| e.text(lang))
    }

    fn parse(bytes: &[u8]) -> serde_json::Result<Self> {
        let mut saved: serde_json::Value = serde_json::from_slice(bytes)?;
        if let Some(file) = saved.as_object_mut()
            && let Some(interface) = file
                .entry("interface")
                .or_insert_with(|| serde_json::json!({}))
                .as_object_mut()
        {
            Interface::keep_earlier_behavior(interface);
        }
        serde_json::from_value(saved)
    }

    /// Write only what changed since `previous`. Another window may have saved
    /// something else in the meantime, and another version may have written fields
    /// that this one does not know. A list changed here is returned as saved.
    pub(crate) fn save_changes(&self, path: &Path, previous: &Self) -> Result<Self, UiError> {
        with_write_lock(path, unsaved_settings, || {
            let failed = |e: serde_json::Error| unsaved_settings().with_detail(e);
            let mut next = self.clone();
            let mut file = match fs::read(path) {
                Ok(bytes) => {
                    let invalid = |e: serde_json::Error| {
                        UiError::new(
                            "Invalid settings file. The original was kept",
                            "配置文件格式有误，已保留原文件",
                        )
                        .with_detail(e)
                    };
                    let saved = Self::parse(&bytes).map_err(invalid)?;
                    merge_list(&saved.servers, &previous.servers, &mut next.servers);
                    merge_list(
                        &saved.search_engines,
                        &previous.search_engines,
                        &mut next.search_engines,
                    );
                    serde_json::from_slice(&bytes).map_err(invalid)?
                }
                Err(e) if e.kind() == ErrorKind::NotFound => {
                    serde_json::to_value(self).map_err(failed)?
                }
                Err(e) => {
                    return Err(UiError::new("Cannot read settings", "无法读取设置").with_detail(e));
                }
            };
            let shortcuts_changed = self.shortcuts_changed(previous);
            let previous = serde_json::to_value(previous).map_err(failed)?;
            merge(
                &mut file,
                &previous,
                serde_json::to_value(&next).map_err(failed)?,
            );
            let bytes = serde_json::to_vec_pretty(&file).map_err(failed)?;
            if shortcuts_changed {
                // Another window can bind a different action to the same key
                // after the editor checks it. Validate under the write lock.
                let merged: Self = serde_json::from_value(file).map_err(failed)?;
                merged
                    .validate_shortcuts(next.language)
                    .map_err(|reason| unsaved_settings().with_detail(reason))?;
                next.shortcuts = merged.shortcuts;
                next.ai.open_key = merged.ai.open_key;
                next.ai.next_key = merged.ai.next_key;
                next.ai.previous_key = merged.ai.previous_key;
            }
            save_linked(path, &bytes).map_err(|e| unsaved_settings().with_detail(e))?;
            Ok(next)
        })
    }

    /// Start a settings file if there is none. Sessions that the user deleted with
    /// the file must not come back when only an option changes.
    pub(crate) fn create(path: &Path) -> Result<(), UiError> {
        if path.exists() {
            return Ok(());
        }
        Self::default().save_changes(path, &Self::default())?;
        Ok(())
    }

    /// Keep the sessions and defaults, language, shortcuts, assistant and the
    /// options of the command input, and reset every other preference.
    pub(crate) fn restore_defaults(&mut self) {
        let old = std::mem::take(self);
        self.language = old.language;
        self.session_defaults = old.session_defaults;
        self.servers = old.servers;
        self.ai = old.ai;
        self.shortcuts = old.shortcuts;
        self.private_commands = old.private_commands;
        self.paste_to_command_bar = old.paste_to_command_bar;
        self.save_command_history = old.save_command_history;
        self.interface.last_shells = old.interface.last_shells;
    }
}

fn merge(file: &mut serde_json::Value, previous: &serde_json::Value, next: serde_json::Value) {
    use serde_json::Value::Object;
    if *previous == next {
        return;
    }
    if let (Object(file), Object(previous), Object(next)) = (&mut *file, previous, &next) {
        for key in previous.keys().filter(|key| !next.contains_key(*key)) {
            file.remove(key);
        }
        for (key, value) in next {
            match previous.get(key) {
                Some(old) if old == value => (),
                Some(old) if file.contains_key(key) => merge(&mut file[key], old, value.clone()),
                _ => {
                    file.insert(key.clone(), value.clone());
                }
            }
        }
    } else {
        *file = next;
    }
}

/// Keep what another window added to or removed from a list since `previous`.
fn merge_list<T: Clone + PartialEq>(saved: &[T], previous: &[T], next: &mut Vec<T>) {
    if next == previous || saved == previous {
        return;
    }
    next.retain(|item| saved.contains(item) || !previous.contains(item));
    for item in saved.iter().filter(|item| !previous.contains(item)) {
        if !next.contains(item) {
            next.push(item.clone());
        }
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

/// Settings can be a link into a dotfiles repository. Replace its target, not the link.
fn save_linked(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    match path.canonicalize() {
        Ok(target) => save_private(&target, bytes),
        // The target can be on a disk that is not mounted.
        Err(e) if path.is_symlink() => Err(e),
        Err(_) => save_private(path, bytes),
    }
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
    fn saving_a_change_keeps_unknown_fields_and_what_another_window_saved() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let file = serde_json::json!({
            "future": {"nested": [1, 2]},
            "theme": "Light",
            "interface": {"caret_line": false, "future_option": 7},
            "session_defaults": {"future_default": true, "local": {"future_local": "x"}},
            "servers": [{"host": "test.invalid", "future_server": 1,
                         "options": {"future_session": 2, "label": "kept"}}]
        });
        fs::write(&path, file.to_string()).unwrap();
        let first = Settings::read(&path).unwrap();
        let second = first.clone();
        let mut changed = first.clone();
        changed.interface.caret_word = true;
        changed.servers[0].host = "renamed.invalid".into();
        changed.save_changes(&path, &first).unwrap();
        // The second window still has the settings it started with.
        let mut other = second.clone();
        other.language = crate::Language::SimplifiedChinese;
        other.save_changes(&path, &second).unwrap();

        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mut expected = file;
        expected["interface"]["caret_word"] = true.into();
        expected["language"] = "SimplifiedChinese".into();
        assert_eq!(saved["servers"][0]["host"], "renamed.invalid");
        assert_eq!(saved["servers"][0]["future_server"], 1);
        assert_eq!(saved["servers"][0]["options"]["future_session"], 2);
        assert_eq!(saved["servers"][0]["options"]["label"], "kept");
        expected["servers"] = saved["servers"].clone();
        assert_eq!(saved, expected);
    }

    #[test]
    fn two_windows_can_both_change_the_saved_sessions() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let with = |hosts: &[&str]| Settings {
            servers: hosts
                .iter()
                .map(|host| Server {
                    host: (*host).into(),
                    ..Default::default()
                })
                .collect(),
            ..Settings::default()
        };
        let start = with(&["one", "two"]);
        start.save(&path).unwrap();
        with(&["one", "two", "three"])
            .save_changes(&path, &start)
            .unwrap();
        // The second window deletes the first session and adds another one.
        let shown = with(&["two", "four"]).save_changes(&path, &start).unwrap();
        assert_eq!(shown.servers, Settings::read(&path).unwrap().servers);
        let hosts = |settings: Settings| -> Vec<String> {
            settings.servers.into_iter().map(|s| s.host).collect()
        };
        assert_eq!(
            hosts(Settings::read(&path).unwrap()),
            ["two", "four", "three"]
        );
        // An unrelated option leaves the list alone.
        let mut option = start.clone();
        option.theme = Theme::Light;
        option.save_changes(&path, &start).unwrap();
        assert_eq!(Settings::read(&path).unwrap().servers.len(), 3);
    }

    #[test]
    fn an_upgrade_keeps_the_behavior_that_had_no_setting_before() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        // Written by the first version with these preferences, without a language.
        fs::write(
            &path,
            r#"{"theme":"Light","font_size":15,"interface":{"startup_shell":true}}"#,
        )
        .unwrap();
        let old = Settings::read(&path).unwrap();
        assert_eq!(old.language, crate::Language::English);
        assert_eq!((old.theme, old.font_size), (Theme::Light, 15.));
        assert!(old.interface.startup_shell && !old.interface.restore_shells);
        assert_eq!(old.interface.hover_tab, 0.);
        assert_eq!(old.interface.double_click, crate::TabAction::Rename);
        assert_eq!(old.interface.middle_click, crate::TabAction::Close);
        assert_eq!(old.interface.history_days, 0);
        assert!(old.interface.confirm_paste_alternate && !old.interface.hide_pointer);
        assert!(!old.interface.caret_word && !old.interface.highlight_pair);
        assert_eq!(old.interface.elide, crate::Elide::Right);
        assert_eq!(old.interface.history_size, 1000);

        let missing = Settings::read(&temp.path().join("none.json")).unwrap();
        assert_eq!(missing, Settings::default());
        assert!(missing.interface.restore_shells);
        // Once saved, the new defaults do not turn into the earlier ones.
        let fresh = temp.path().join("fresh.json");
        let mut next = missing.clone();
        next.theme = Theme::Light;
        next.save_changes(&fresh, &missing).unwrap();
        assert_eq!(Settings::read(&fresh).unwrap(), next);
    }

    #[test]
    fn restoring_defaults_keeps_sessions_the_language_and_the_assistant() {
        let mut settings = Settings {
            language: crate::Language::SimplifiedChinese,
            theme: Theme::Light,
            font_size: 20.,
            private_commands: true,
            save_command_history: true,
            servers: vec![Server {
                host: "kept.invalid".into(),
                ..Default::default()
            }],
            ..Settings::default()
        };
        settings.interface.caret_line = false;
        settings.search_engines.clear();
        settings.ai.enabled = false;
        let old = settings.clone();
        settings.restore_defaults();
        assert_eq!(settings.language, old.language);
        assert_eq!(settings.servers, old.servers);
        assert_eq!(settings.ai, old.ai);
        assert!(settings.private_commands && settings.save_command_history);
        assert_eq!(settings.interface, Interface::default());
        assert_eq!((settings.theme, settings.font_size), (Theme::Dark, 13.));
        assert_eq!(settings.search_engines, SearchEngine::defaults());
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
        assert!(next.save_changes(&path, &Settings::default()).is_err());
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
        assert!(next.save_changes(&path, &original).is_err());
        assert!(Settings::default().save(&path).is_err());
        assert_eq!(Settings::read(&path).unwrap(), original);
        flock(&lock, FlockOperation::Unlock).unwrap();
        Settings::default().save(&path).unwrap();
        next.save_changes(&path, &original).unwrap();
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

    #[cfg(unix)]
    #[test]
    fn saving_through_a_link_keeps_the_link() {
        let tmp = tempfile::tempdir().unwrap();
        let (path, target) = (
            tmp.path().join("settings.json"),
            tmp.path().join("real.json"),
        );
        Settings::default().save(&target).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let next = Settings {
            private_commands: true,
            ..Default::default()
        };
        next.save_changes(&path, &Settings::default()).unwrap();
        assert!(path.is_symlink());
        assert!(Settings::read(&target).unwrap().private_commands);
        fs::remove_file(&target).unwrap();
        assert!(next.save(&path).is_err());
        assert!(path.is_symlink());
    }
}
