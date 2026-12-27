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
            group: self.group.trim().into(),
            description: self.description.trim().into(),
        }
    }

    pub fn args(&self, protocol: Protocol) -> Result<Vec<String>, String> {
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
            return Err("请填写主机名、SSH 别名或 IP 地址，端口请单独填写".into());
        }
        if !valid(&self.user) {
            return Err("用户名只能包含字母、数字、下划线、点和连字符，不能以连字符开头".into());
        }
        let mut args = Vec::new();
        if !self.port.is_empty() {
            let port = self
                .port
                .parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or("端口必须是 1 到 65535 之间的整数")?;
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
        if !self.identity.is_empty() {
            let path = expand_home(&self.identity);
            if !path.is_absolute() || !path.is_file() {
                return Err("找不到指定的身份文件，请选择文件或留空使用 SSH 默认配置".into());
            }
            args.extend(["-i".into(), path.to_string_lossy().into_owned()]);
        }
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
    Local(Shell, PathBuf),
    Remote(Protocol, Server),
}

#[derive(Debug)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

impl Target {
    pub fn name(&self) -> String {
        match self {
            Self::Local(shell, _) => shell.label(),
            Self::Remote(Protocol::Ssh, server) => server.label().to_owned(),
            Self::Remote(Protocol::Sftp, server) => format!("SFTP · {}", server.label()),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Local(..) => "本地",
            Self::Remote(protocol, _) => protocol.label(),
        }
    }

    pub fn launch(&self) -> Result<Launch, String> {
        match self {
            Self::Local(shell, cwd) => {
                if !cwd.is_absolute() || !cwd.is_dir() {
                    return Err("启动目录不存在或不是绝对路径".into());
                }
                // Alacritty's Unix child ignores chdir errors. Stat an entry inside
                // the directory to check search permission without listing it.
                std::fs::metadata(cwd.join(".")).map_err(|e| format!("无法进入启动目录 · {e}"))?;
                Ok(Launch {
                    program: shell.path(),
                    args: vec!["-l".into()],
                    cwd: cwd.clone(),
                })
            }
            Self::Remote(protocol, server) => Ok(Launch {
                program: match protocol {
                    Protocol::Ssh => "/usr/bin/ssh",
                    Protocol::Sftp => "/usr/bin/sftp",
                }
                .into(),
                args: server.args(*protocol)?,
                cwd: home(),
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
        let target = Target::Local(Shell::Sh, blocked);
        assert!(target.launch().is_err());
    }
}
