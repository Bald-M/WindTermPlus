//! Advanced, per-session overrides. Leaving an OpenSSH option unset preserves
//! the user's existing host configuration, including its stricter policies.
use super::{Protocol, Server, UiError};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    #[default]
    Mac,
    Linux,
    Windows,
}

impl Platform {
    pub const HOST: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeyAction {
    #[default]
    Automatic,
    Backspace,
    Delete,
}

/// Stable row-major index in the session icon picker. The first 100 entries
/// are color/shape pairs, followed by the original 18 presets and additional technology icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16")]
pub struct SessionIcon(u16);

impl SessionIcon {
    pub const COUNT: u16 = 320;
    // Custom IDs must never move when built-in icons are appended.
    pub(crate) const CUSTOM: u16 = 0x8000;
    pub(crate) const CUSTOM_LIMIT: u16 = 128;
    pub const DEFAULT: Self = Self(40);

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<u16> for SessionIcon {
    type Error = &'static str;
    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if value < Self::COUNT || (Self::CUSTOM..Self::CUSTOM + Self::CUSTOM_LIMIT).contains(&value)
        {
            Ok(Self(value))
        } else {
            Err("invalid session icon")
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionOptions {
    pub password: bool,
    pub public_key: bool,
    pub interactive: bool,
    pub gssapi: bool,
    pub agent: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub startup_command: String,
    #[serde(skip_serializing_if = "default_delay")]
    pub startup_delay: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forward_x11: Option<bool>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub x11_display: String,
    /// Display order only. Never turn a list of reference rows into an
    /// OpenSSH configuration, which could re-enable obsolete algorithms.
    #[serde(skip_serializing_if = "default_order")]
    pub display_order: [Vec<String>; 4],
    pub other_identities: [String; 2],
    pub keepalive: Option<u16>,
    pub timeout: Option<u16>,
    pub tcp_keepalive: Option<bool>,
    pub jump_host: Option<String>,
    pub sftp: bool,
    pub preserve_times: bool,
    pub terminal: TerminalOptions,
    #[serde(flatten)]
    pub other: crate::settings::Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalOptions {
    #[serde(skip_serializing_if = "crate::LogOptions::is_default")]
    pub logging: Box<crate::LogOptions>,
    #[serde(skip_serializing_if = "ModemOptions::is_default")]
    pub modem: Box<ModemOptions>,
    pub wrap: bool,
    pub new_line: bool,
    pub cursor_keys: bool,
    pub backspace: KeyAction,
    pub delete: KeyAction,
    pub scrollback: Option<usize>,
    pub cursor: Option<crate::Cursor>,
    pub separators: Option<String>,
    pub mute: bool,
    pub bell_interval: u16,
    pub follow_title: bool,
    /// Unset means visible.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sysmon: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<SessionIcon>,
    #[serde(flatten)]
    pub other: crate::settings::Unknown,
}

impl TerminalOptions {
    /// Punctuation shown on the Selection page. The terminal also breaks on
    /// whitespace by default, while keeping complete paths and filenames.
    pub(crate) const WORD_SEPARATORS: &'static str = r#"`!@#$^*()=[{]}|;:'",<>?"#;
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModemProtocol {
    X,
    Y,
    #[default]
    Z,
}

/// Transfer presets are kept separately from both the SSH login command
/// and the OpenSSH SFTP prompt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModemOptions {
    pub protocol: ModemProtocol,
    pub upload_directory: String,
    pub download_directory: String,
    pub remember: bool,
    pub commands: [String; 3],
    pub use_1k: [bool; 2],
    #[serde(flatten)]
    pub other: crate::Unknown,
}

impl Default for ModemOptions {
    fn default() -> Self {
        Self {
            protocol: ModemProtocol::Z,
            upload_directory: String::new(),
            download_directory: String::new(),
            remember: false,
            commands: ["rx".into(), "rb".into(), "rz".into()],
            use_1k: [false, true],
            other: Default::default(),
        }
    }
}

impl ModemOptions {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

fn default_order(value: &[Vec<String>; 4]) -> bool {
    value.iter().all(Vec::is_empty)
}

fn default_delay(value: &u16) -> bool {
    *value == 1
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            password: true,
            public_key: true,
            interactive: true,
            gssapi: true,
            agent: true,
            startup_command: String::new(),
            startup_delay: 1,
            forward_x11: None,
            x11_display: String::new(),
            display_order: Default::default(),
            other_identities: Default::default(),
            keepalive: None,
            timeout: None,
            tcp_keepalive: None,
            jump_host: None,
            sftp: true,
            preserve_times: false,
            terminal: TerminalOptions::default(),
            other: Default::default(),
        }
    }
}

impl Default for TerminalOptions {
    fn default() -> Self {
        Self {
            logging: Default::default(),
            modem: Default::default(),
            wrap: true,
            new_line: false,
            cursor_keys: false,
            backspace: KeyAction::Automatic,
            delete: KeyAction::Automatic,
            scrollback: None,
            cursor: None,
            separators: None,
            mute: false,
            bell_interval: 2,
            follow_title: false,
            sysmon: None,
            icon: None,
            other: Default::default(),
        }
    }
}

impl SessionOptions {
    pub(crate) fn validate_interactive(&self) -> Result<(), UiError> {
        if self.startup_command.contains(['\0', '\r', '\n']) {
            return Err(UiError::new(
                "Enter a single command line.",
                "认证后执行的命令只能包含一行。",
            ));
        }
        let display = self.x11_display.trim();
        if self.forward_x11 == Some(true) && !display.is_empty() {
            let valid = display.rsplit_once(':').is_some_and(|(host, screen)| {
                !host.starts_with('-')
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
                    && screen.split('.').count() <= 2
                    && screen
                        .split('.')
                        .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            });
            if !valid {
                return Err(UiError::new(
                    "Enter an X display such as localhost:0.0, or leave it empty to inherit DISPLAY.",
                    "请填写 localhost:0.0 等 X 显示地址，或留空继承 DISPLAY。",
                ));
            }
        }
        Ok(())
    }

    // OpenSSH requests this command on the authenticated channel. Never
    // type into the local PTY, where a password or host-key prompt may own it.
    pub(crate) fn remote_command(&self) -> Option<String> {
        let command = &self.startup_command;
        if command.trim().is_empty() {
            return None;
        }
        let mut script = String::new();
        if self.startup_delay != 0 {
            script.push_str(&format!("sleep {}\n", self.startup_delay));
        }
        script.push_str(command);
        script.push_str("\nexec \"${SHELL:-/bin/sh}\" -l");
        Some(script)
    }

    pub(crate) fn validate_jump_host(alias: &str) -> Result<(), UiError> {
        // Only accept a single host alias. In particular, never pass a
        // proxy command, SSH expansion token, or shell expression.
        if alias.is_empty()
            || alias.starts_with('-')
            || !alias
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err(UiError::new(
                "Enter a valid jump host name or SSH alias.",
                "请输入有效的跳板机名称或 SSH 别名。",
            ));
        }
        Ok(())
    }

    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn append(&self, args: &mut Vec<String>, protocol: Protocol) -> Result<(), UiError> {
        let mut option = |value: String| args.extend(["-o".into(), value]);
        for (allowed, name) in [
            (self.password, "PasswordAuthentication"),
            (self.public_key, "PubkeyAuthentication"),
            (self.interactive, "KbdInteractiveAuthentication"),
            (self.gssapi, "GSSAPIAuthentication"),
        ] {
            if !allowed {
                option(format!("{name}=no"));
            }
        }
        if !self.agent {
            option("IdentityAgent=none".into());
        }
        if let Some(value) = self.tcp_keepalive {
            option(format!("TCPKeepAlive={}", if value { "yes" } else { "no" }));
        }
        if let Some(value) = self.keepalive {
            option(format!("ServerAliveInterval={value}"));
        }
        if let Some(value) = self.timeout {
            option(format!("ConnectTimeout={value}"));
        }
        if protocol == Protocol::Ssh {
            self.validate_interactive()?;
            match self.forward_x11 {
                Some(true) => {
                    option("ForwardX11=yes".into());
                    option("ForwardX11Trusted=no".into());
                }
                Some(false) => option("ForwardX11=no".into()),
                None => {}
            }
        }
        if let Some(alias) = &self.jump_host {
            Self::validate_jump_host(alias)?;
            args.extend(["-J".into(), alias.clone()]);
        }
        if protocol == Protocol::Sftp && self.preserve_times {
            args.push("-p".into());
        }
        Ok(())
    }
}

impl Server {
    pub(crate) fn identity_for(&mut self, platform: Platform) -> &mut String {
        if platform == Platform::HOST {
            return &mut self.identity;
        }
        // Keep the pre-existing 'identity' field for the application host.
        let slot = if (platform as usize) < (Platform::HOST as usize) {
            platform as usize
        } else {
            platform as usize - 1
        };
        &mut self.options.other_identities[slot]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_session_icons_round_trip_but_out_of_range_indices_are_rejected() {
        for index in 0..SessionIcon::COUNT {
            let icon = SessionIcon::try_from(index).unwrap();
            let json = serde_json::to_string(&icon).unwrap();
            assert_eq!(json, index.to_string());
            assert_eq!(serde_json::from_str::<SessionIcon>(&json).unwrap(), icon);
        }
        assert!(serde_json::from_str::<SessionIcon>(&SessionIcon::COUNT.to_string()).is_err());
    }
    #[test]
    fn platform_paths_round_trip_without_examining_other_hosts() {
        let mut server = Server {
            host: "example.test".into(),
            ..Default::default()
        };
        for (platform, path) in [
            (Platform::Mac, "/example/mac"),
            (Platform::Linux, "/example/linux"),
            (Platform::Windows, r"C:\Example\windows"),
        ] {
            *server.identity_for(platform) = path.into();
        }
        let mut restored: Server =
            serde_json::from_slice(&serde_json::to_vec(&server).unwrap()).unwrap();
        assert_eq!(restored.identity_for(Platform::Mac), "/example/mac");
        assert_eq!(restored.identity_for(Platform::Linux), "/example/linux");
        assert_eq!(
            restored.identity_for(Platform::Windows),
            r"C:\Example\windows"
        );
        restored.identity.clear();
        assert_eq!(
            restored.args(Protocol::Ssh).unwrap(),
            ["--", "example.test"]
        );
    }

    #[test]
    fn a_jump_host_is_one_validated_alias_in_both_clients() {
        let mut server = Server {
            host: "example.test".into(),
            ..Default::default()
        };
        for protocol in [Protocol::Ssh, Protocol::Sftp] {
            server.options.jump_host = Some("gateway.test".into());
            assert_eq!(
                server.args(protocol).unwrap(),
                ["-J", "gateway.test", "--", "example.test"]
            );
            for invalid in [
                "",
                "-example",
                "gateway?",
                "host:name",
                "two hosts",
                "host\ntwo",
                "test%h",
            ] {
                server.options.jump_host = Some(invalid.into());
                assert!(server.args(protocol).is_err());
            }
        }
    }
    #[test]
    fn startup_command_and_external_display_only_apply_to_interactive_ssh() {
        let server: Server = serde_json::from_value(serde_json::json!({
            "host":"demo.test","options":{
                "startup_command":"cd '/srv/site' && printf '%s' hello", "startup_delay":2,
                "forward_x11":true,"x11_display":":17.0"
            }
        }))
        .unwrap();
        let shell = crate::connection::Target::Remote(Protocol::Ssh, server.clone())
            .launch()
            .unwrap();
        assert_eq!(shell.env, [("DISPLAY".to_owned(), ":17.0".to_owned())]);
        assert!(shell.args.iter().any(|s| s == "ForwardX11Trusted=no"));
        assert!(shell.args.iter().any(|s| s == "ForwardX11=yes"));
        let end = shell.args.iter().position(|a| a == "--").unwrap();
        assert!(shell.args[..end].iter().any(|a| a == "-t"));
        assert_eq!(&shell.args[end + 1], "demo.test");
        assert!(
            shell.args[end + 2].starts_with("sleep 2\ncd '/srv/site' && printf '%s' hello\nexec ")
        );
        assert_eq!(shell.args.len(), end + 3);
        let sftp = crate::connection::Target::Remote(Protocol::Sftp, server)
            .launch()
            .unwrap();
        assert_eq!(sftp.args, ["--", "demo.test"]);
        assert!(sftp.env.is_empty());
    }

    #[test]
    fn an_escaped_trailing_space_in_the_remote_command_is_preserved() {
        let mut options = SessionOptions {
            startup_command: r"printf hello\ ".into(),
            startup_delay: 0,
            ..SessionOptions::default()
        };
        assert!(
            options
                .remote_command()
                .unwrap()
                .starts_with("printf hello\\ \nexec ")
        );
        options.startup_command = "   ".into();
        assert!(options.remote_command().is_none());
    }

    #[test]
    fn startup_uses_no_local_shell_and_rejects_multiline_or_invalid_display_settings() {
        for display in [
            "-option",
            "host:0\nother",
            "server:0;echo",
            "server:not-a-number",
        ] {
            let server: Server =
                serde_json::from_value(serde_json::json!({"host":"demo.test","options":{
                    "forward_x11":true,"x11_display":display
                }}))
                .unwrap();
            assert!(server.args(Protocol::Ssh).is_err(), "{display:?}");
        }
        for command in ["one\ntwo", "one\rtwo", "one\0two"] {
            let server: Server =
                serde_json::from_value(serde_json::json!({"host":"demo.test","options":{
                    "startup_command":command
                }}))
                .unwrap();
            assert!(server.args(Protocol::Ssh).is_err());
        }
        let server: Server = serde_json::from_str(
            r#"{"host":"demo.test","options":{"forward_x11":false,"startup_delay":8}}"#,
        )
        .unwrap();
        assert_eq!(
            server.args(Protocol::Ssh).unwrap(),
            ["-o", "ForwardX11=no", "--", "demo.test"]
        );
    }
}
