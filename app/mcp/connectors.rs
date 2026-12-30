//! Detect the two supported command-line clients without starting them. Only
//! their own CLI writes a registration, and only on an explicit button click.
use super::Agent;
use crate::language::UiError;
use serde::Deserialize;
use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

const NAME: &str = "windtermplus";
pub(crate) const AGENTS: [Agent; 2] = [Agent::Codex, Agent::Claude];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Checking,
    Missing,
    Available,
    Registered,
    Conflict,
    Error,
}

// The CLI runs in an isolated temporary directory. Relative paths would
// resolve differently there, so never fall back to the default profile.
pub(super) fn config_path(agent: Agent, home: &Path, base: Option<PathBuf>) -> Option<PathBuf> {
    if base.as_ref().is_some_and(|path| !path.is_absolute()) {
        return None;
    }
    match agent {
        Agent::Codex => Some(
            base.unwrap_or_else(|| home.join(".codex"))
                .join("config.toml"),
        ),
        Agent::Claude => Some(base.as_deref().unwrap_or(home).join(".claude.json")),
        Agent::Other => None,
    }
}

pub(crate) struct Registration {
    pub agent: Agent,
    pub executable: PathBuf,
    pub config: PathBuf,
    pub cli: Option<PathBuf>,
}

// Only deserialize our own entry. In particular, never print config contents,
// parser diagnostics or CLI output, all of which may contain credentials.
#[derive(Deserialize, Default)]
struct Clients {
    #[serde(default, alias = "mcpServers")]
    mcp_servers: Entries,
}

#[derive(Deserialize, Default)]
struct Entries {
    windtermplus: Option<serde_json::Value>,
}

/// Where to look for a client. An app opened from Finder has a short PATH.
fn search_paths(name: &str, home: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .collect();
    paths.push(home.join(".local/bin"));
    #[cfg(unix)]
    paths.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);
    #[cfg(target_os = "macos")]
    if name == "codex" {
        paths.push("/Applications/Codex.app/Contents/Resources".into());
    }
    paths
}

/// The PATH for a client. One installed by npm is a script that needs `node`,
/// usually from the same directory or another one that we searched.
pub(super) fn client_path(name: &str, home: &Path, cli: &Path) -> Option<OsString> {
    let paths = cli.parent().map(Path::to_owned).into_iter();
    env::join_paths(paths.chain(search_paths(name, home))).ok()
}

fn locate(name: &str, home: &Path) -> Option<PathBuf> {
    // npm on Windows installs a batch file.
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    search_paths(name, home)
        .into_iter()
        .flat_map(|dir| suffixes.iter().map(move |s| dir.join(format!("{name}{s}"))))
        .find(|file| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            }
            #[cfg(windows)]
            file.is_file()
        })
}

impl Registration {
    pub fn detect(agent: Agent) -> Option<Self> {
        let home = dirs::home_dir()?;
        let key = match agent {
            Agent::Codex => "CODEX_HOME",
            Agent::Claude => "CLAUDE_CONFIG_DIR",
            Agent::Other => return None,
        };
        let config = config_path(agent, &home, env::var_os(key).map(PathBuf::from))?;
        let executable = env::current_exe().ok()?;
        executable.to_str()?;
        Some(Self {
            agent,
            config,
            executable,
            cli: locate(agent.arg(), &home),
        })
    }

    pub fn status(&self) -> Status {
        if self.cli.is_none() {
            return Status::Missing;
        }
        match fs::metadata(&self.config) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Status::Available,
            Ok(meta) if meta.is_file() && meta.len() <= 16 * 1024 * 1024 => (),
            _ => return Status::Error,
        }
        let Ok(data) = fs::read_to_string(&self.config) else {
            return Status::Error;
        };
        let clients: Option<Clients> = match self.agent {
            Agent::Codex => toml::from_str(&data).ok(),
            Agent::Claude => serde_json::from_str(&data).ok(),
            Agent::Other => None,
        };
        let Some(clients) = clients else {
            return Status::Error;
        };
        let Some(entry) = clients.mcp_servers.windtermplus else {
            return Status::Available;
        };
        let owned = entry["command"]
            .as_str()
            .is_some_and(|s| Path::new(s) == self.executable)
            && entry["args"] == serde_json::json!(["--mcp-stdio", self.agent.arg()])
            && entry.as_object().is_some_and(|fields| {
                fields.iter().all(|(key, value)| match key.as_str() {
                    "command" | "args" => true,
                    "type" => value == "stdio",
                    "env" => value.as_object().is_some_and(|m| m.is_empty()),
                    _ => false,
                })
            });
        if owned {
            Status::Registered
        } else {
            Status::Conflict
        }
    }

    pub async fn change(&self, add: bool) -> Result<(), UiError> {
        let before = if add {
            Status::Available
        } else {
            Status::Registered
        };
        if self.status() != before {
            return Err(UiError::new(
                "Client configuration changed. Refresh and try again.",
                "客户端配置已更改，请刷新后重试。",
            ));
        }
        let failure = || {
            UiError::new(
                "Cannot update the MCP entry. Check the client CLI and its configuration.",
                "无法更新 MCP 配置，请检查客户端命令及其配置。",
            )
        };
        let cli = self.cli.as_ref().ok_or_else(failure)?;
        let mut command = tokio::process::Command::new(cli);
        if let Some(home) = dirs::home_dir()
            && let Some(path) = client_path(self.agent.arg(), &home, cli)
        {
            command.env("PATH", path);
        }
        command.args(["mcp", if add { "add" } else { "remove" }]);
        if self.agent == Agent::Claude {
            command.args(["--scope", "user"]);
            if add {
                command.args(["--transport", "stdio"]);
            }
        }
        command.arg(NAME);
        if add {
            command
                .arg("--")
                .arg(&self.executable)
                .args(["--mcp-stdio", self.agent.arg()]);
        }
        // Avoid picking up project-specific settings from the terminal's cwd.
        let cwd = tempfile::tempdir().map_err(|_| failure())?;
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        let process = command
            .current_dir(cwd.path())
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let result = tokio::time::timeout(Duration::from_secs(15), process).await;
        let expected = if add {
            Status::Registered
        } else {
            Status::Available
        };
        if matches!(result, Ok(Ok(status)) if status.success()) && self.status() == expected {
            Ok(())
        } else {
            Err(failure())
        }
    }
}

pub(crate) fn manual_config(exe: &Path) -> Option<String> {
    let exe = exe.to_str()?;
    serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": { "windtermplus": { "command": exe, "args": ["--mcp-stdio", "manual"] } }
    }))
    .ok()
}
