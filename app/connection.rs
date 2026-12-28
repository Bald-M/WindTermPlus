mod options;
use crate::language::UiError;
pub use options::{KeyAction, Platform, SessionIcon, SessionOptions, TerminalOptions};
use serde::{Deserialize, Serialize};
use std::{env, net::Ipv6Addr, path::PathBuf};

#[derive(Clone, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Server {
    pub protocol: Protocol,
    pub name: String,
    pub host: String,
    pub user: String,
    pub port: String,
    pub identity: String,
    #[serde(skip_serializing_if = "SessionOptions::is_default")]
    pub options: Box<SessionOptions>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    #[default]
    Ssh,
    Sftp,
}

impl Protocol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ssh => "SSH",
            Self::Sftp => "SFTP",
        }
    }
}

impl Server {
    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            &self.host
        } else {
            &self.name
        }
    }

    pub fn trimmed(&self) -> Self {
        Self {
            protocol: self.protocol,
            name: self.name.trim().into(),
            host: self.host.trim().into(),
            user: self.user.trim().into(),
            port: self.port.trim().into(),
            identity: self.identity.trim().into(),
            options: self.options.clone(),
            group: self.group.trim().into(),
            description: self.description.trim().into(),
        }
    }

    pub fn args(&self, protocol: Protocol) -> Result<Vec<String>, String> {
        self.client_args(protocol)
            .map_err(|e| e.text(crate::Language::English))
    }

    pub(crate) fn identity_path(&self) -> Result<Option<PathBuf>, UiError> {
        if self.identity.is_empty() {
            return Ok(None);
        }
        let path = expand_home(&self.identity);
        if !path.is_absolute() || !path.is_file() {
            return Err(UiError::new(
                "Identity file not found. Choose a file or leave it empty to use the SSH configuration.",
                "找不到指定的身份文件，请选择文件或留空使用 SSH 默认配置",
            ));
        }
        Ok(Some(path))
    }

    pub(crate) fn client_args(&self, protocol: Protocol) -> Result<Vec<String>, UiError> {
        if protocol == Protocol::Sftp && !self.options.sftp {
            return Err(UiError::new(
                "SFTP is disabled for this session.",
                "此会话未启用 SFTP。",
            ));
        }
        let valid = |s: &str| {
            !s.starts_with('-')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        };
        let host = self
            .host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(&self.host);
        let ipv6 = host.parse::<Ipv6Addr>().is_ok();
        if host.is_empty() || (!ipv6 && !valid(&self.host)) {
            return Err(UiError::new(
                "Enter a host name, SSH alias or IP address. Enter the port separately.",
                "请填写主机名、SSH 别名或 IP 地址，端口请单独填写",
            ));
        }
        if !valid(&self.user) {
            return Err(UiError::new(
                "Use letters, digits, underscores, dots or hyphens for the user name. Do not start with a hyphen.",
                "用户名只能包含字母、数字、下划线、点和连字符，不能以连字符开头",
            ));
        }
        let mut args = Vec::new();
        if !self.port.is_empty() {
            let port = self
                .port
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or(UiError::new(
                    "The port must be an integer between 1 and 65535.",
                    "端口必须是 1 到 65535 之间的整数",
                ))?;
            args.push(
                if protocol == Protocol::Ssh {
                    "-p"
                } else {
                    "-P"
                }
                .into(),
            );
            args.push(port.to_string());
        }
        if let Some(path) = self.identity_path()? {
            args.extend(["-i".into(), path.to_string_lossy().into_owned()]);
        }
        self.options.append(&mut args, protocol)?;
        let mut destination = if ipv6 && protocol == Protocol::Sftp {
            format!("[{host}]")
        } else {
            host.to_owned()
        };
        if !self.user.is_empty() {
            destination = format!("{}@{destination}", self.user);
        }
        // Pass a literal argv to the system client, never an interpolated shell command.
        args.extend(["--".into(), destination]);
        Ok(args)
    }
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub fn expand_home(value: &str) -> PathBuf {
    match value {
        "~" | "" => home(),
        s if s.starts_with("~/") => home().join(&s[2..]),
        _ => PathBuf::from(value),
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Shell {
    #[default]
    Login,
    Bash,
    Csh,
    Dash,
    Ksh,
    Sh,
    Tcsh,
    Zsh,
}

impl Shell {
    pub fn installed() -> impl Iterator<Item = Self> {
        use Shell::*;
        [Bash, Csh, Dash, Ksh, Sh, Tcsh, Zsh]
            .into_iter()
            .filter(|shell| std::path::Path::new(&shell.path()).is_file())
    }

    pub fn path(self) -> String {
        match self {
            Self::Login => env::var("SHELL")
                .ok()
                .filter(|s| {
                    let p = std::path::Path::new(s);
                    p.is_absolute() && p.is_file()
                })
                .unwrap_or_else(|| {
                    if cfg!(target_os = "macos") {
                        "/bin/zsh"
                    } else {
                        "/bin/sh"
                    }
                    .into()
                }),
            Self::Zsh => "/bin/zsh".into(),
            Self::Bash => "/bin/bash".into(),
            Self::Csh => "/bin/csh".into(),
            Self::Dash => "/bin/dash".into(),
            Self::Ksh => "/bin/ksh".into(),
            Self::Sh => "/bin/sh".into(),
            Self::Tcsh => "/bin/tcsh".into(),
        }
    }

    pub fn label(self) -> String {
        self.path().rsplit('/').next().unwrap_or("shell").to_owned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Local(Shell, PathBuf, TerminalOptions),
    Remote(Protocol, Server),
}

#[derive(Debug)]
pub struct Launch {
    pub profile: TerminalOptions,
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

// Alacritty's Unix child ignores chdir errors. Stat an entry inside
// the directory to check search permission without listing it.
pub(crate) fn check_entry(dir: &std::path::Path) -> Result<(), UiError> {
    std::fs::metadata(dir.join(".")).map_err(|e| {
        UiError::new("Cannot open the start directory", "无法进入启动目录").with_detail(e)
    })?;
    Ok(())
}

impl Target {
    pub fn terminal_options(&self) -> &TerminalOptions {
        match self {
            Self::Local(_, _, options) => options,
            Self::Remote(_, server) => &server.options.terminal,
        }
    }

    pub fn show_sysmon(&self) -> bool {
        self.terminal_options()
            .sysmon
            .unwrap_or(matches!(self, Self::Local(..)))
    }

    /// Only an SSH pane with file transfers enabled can open a companion SFTP pane.
    pub(crate) fn sftp_source(&self) -> Option<&Server> {
        match self {
            Self::Remote(Protocol::Ssh, server) if server.options.sftp => Some(server),
            _ => None,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Self::Local(shell, ..) => shell.label(),
            Self::Remote(Protocol::Ssh, server) => server.label().to_owned(),
            Self::Remote(Protocol::Sftp, server) => format!("SFTP · {}", server.label()),
        }
    }

    pub fn kind(&self, lang: crate::Language) -> &'static str {
        match self {
            Self::Local(..) => lang.pick("Local", "本地"),
            Self::Remote(protocol, _) => protocol.label(),
        }
    }

    pub fn launch(&self) -> Result<Launch, UiError> {
        match self {
            Self::Local(shell, cwd, _) => {
                if !cwd.is_absolute() || !cwd.is_dir() {
                    return Err(UiError::new(
                        "The start directory must be an existing absolute path.",
                        "启动目录不存在或不是绝对路径",
                    ));
                }
                check_entry(cwd)?;
                Ok(Launch {
                    profile: self.terminal_options().clone(),
                    program: shell.path(),
                    args: vec!["-l".into()],
                    cwd: cwd.clone(),
                    env: Vec::new(),
                })
            }
            Self::Remote(protocol, server) => Ok(Launch {
                profile: self.terminal_options().clone(),
                program: match protocol {
                    Protocol::Ssh => "/usr/bin/ssh",
                    Protocol::Sftp => "/usr/bin/sftp",
                }
                .into(),
                args: server.client_args(*protocol)?,
                cwd: home(),
                env: Vec::new(),
            }),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Server {
        Server {
            host: "server.lab".into(),
            user: "test".into(),
            port: "2222".into(),
            ..Server::default()
        }
    }

    #[test]
    fn ssh_uses_literal_arguments_and_leaves_default_port_to_config() {
        let mut server = host();
        assert_eq!(
            server.args(Protocol::Ssh).unwrap(),
            ["-p", "2222", "--", "test@server.lab"]
        );
        server.port.clear();
        server.user.clear();
        assert_eq!(server.args(Protocol::Ssh).unwrap(), ["--", "server.lab"]);
    }

    #[test]
    fn sftp_uses_uppercase_port_and_brackets_ipv6() {
        let mut server = host();
        server.host = "::1".into();
        assert_eq!(
            server.args(Protocol::Sftp).unwrap(),
            ["-P", "2222", "--", "test@[::1]"]
        );
        assert_eq!(
            server.args(Protocol::Ssh).unwrap().last().unwrap(),
            "test@::1"
        );
    }

    #[test]
    fn rejects_invalid_connection_fields() {
        for host in [
            "",
            "-oSomething",
            "a b",
            "x;echo",
            "bad@name",
            "host:22",
            "user\nname",
        ] {
            let server = Server {
                host: host.into(),
                ..Default::default()
            };
            assert!(server.args(Protocol::Ssh).is_err(), "{host:?}");
        }
        for port in ["0", "65536", "abc"] {
            let server = Server {
                port: port.into(),
                ..host()
            };
            assert!(server.args(Protocol::Sftp).is_err());
        }
    }
}

#[cfg(test)]
mod client_tests {
    use super::*;
    #[test]
    fn identity_is_a_single_argument_even_with_spaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key with spaces");
        std::fs::write(&path, "").unwrap();
        let server = Server {
            host: "example.test".into(),
            identity: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let args = server.args(Protocol::Ssh).unwrap();
        assert_eq!(args, ["-i", path.to_str().unwrap(), "--", "example.test"]);
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn openssh_resolves_the_exact_requested_target_without_connecting() {
        let server = Server {
            host: "example.test".into(),
            user: "demo".into(),
            port: "2222".into(),
            ..Default::default()
        };
        let launch = Target::Remote(Protocol::Ssh, server).launch().unwrap();
        let out = std::process::Command::new(launch.program)
            .args(["-F", "/dev/null", "-G"])
            .args(launch.args)
            .output()
            .unwrap();
        assert!(out.status.success());
        let config = String::from_utf8(out.stdout).unwrap();
        for field in ["hostname example.test", "user demo", "port 2222"] {
            assert!(config.lines().any(|s| s == field));
        }
    }
    #[cfg(unix)]
    #[test]
    fn opening_a_terminal_in_a_non_searchable_directory_never_falls_back_to_the_app_directory() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("blocked");
        std::fs::create_dir(&blocked).unwrap();
        std::fs::set_permissions(&blocked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::metadata(blocked.join(".")).is_ok() {
            return; // A privileged account may still enter the directory.
        }
        let target = Target::Local(Shell::Sh, blocked, Default::default());
        assert!(target.launch().is_err());
    }
}

#[cfg(test)]
mod advanced_tests {
    use super::*;
    #[test]
    fn preserve_times_and_modes_is_only_passed_to_sftp_when_requested() {
        let mut server = Server {
            host: "node.test".into(),
            ..Default::default()
        };
        for preserve in [false, true] {
            server.options.preserve_times = preserve;
            assert_eq!(server.args(Protocol::Ssh).unwrap(), ["--", "node.test"]);
            let args = server.args(Protocol::Sftp).unwrap();
            assert_eq!(args.iter().any(|v| v == "-p"), preserve);
            assert_eq!(args[args.len() - 2..], ["--", "node.test"]);
        }
    }

    #[test]
    fn disabling_authentication_methods_restricts_both_clients_without_affecting_host_key_checks() {
        let profile:Server=serde_json::from_str(r#"{"host":"node.test","options":{"password":false,"public_key":false,"interactive":false,"gssapi":false,"agent":false,"keepalive":60,"timeout":20}}"#).unwrap();
        for protocol in [Protocol::Ssh, Protocol::Sftp] {
            let args = profile.args(protocol).unwrap();
            for option in [
                "PasswordAuthentication=no",
                "PubkeyAuthentication=no",
                "KbdInteractiveAuthentication=no",
                "GSSAPIAuthentication=no",
                "IdentityAgent=none",
                "ServerAliveInterval=60",
                "ConnectTimeout=20",
            ] {
                assert!(
                    args.windows(2).any(|pair| pair == ["-o", option]),
                    "missing {option}"
                );
            }
            assert!(!args.iter().any(|a| a.contains("HostKeyChecking=no")));
            assert_eq!(args[args.len() - 2..], ["--", "node.test"]);
        }
    }
}
