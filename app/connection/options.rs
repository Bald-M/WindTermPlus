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
/// are color/shape pairs, followed by 18 operating system and shell icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8")]
pub struct SessionIcon(u8);

impl SessionIcon {
    pub const COUNT: u8 = 118;
    pub const DEFAULT: Self = Self(40);

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<u8> for SessionIcon {
    type Error = &'static str;
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value < Self::COUNT {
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
    /// Unset follows the protocol default, visible for Shell and hidden for SSH.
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

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            password: true,
            public_key: true,
            interactive: true,
            gssapi: true,
            agent: true,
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
        assert!(serde_json::from_str::<SessionIcon>("118").is_err());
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
}
