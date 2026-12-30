//! Answer the password prompt of the system OpenSSH client once. The password
//! stays in memory. It never enters arguments, the environment, or a file.
use super::{lines::wraps, prompt::push, *};
use crate::connection::Server;
use std::{process::Stdio, time::Duration};

/// Long enough to check a new host key first.
const LIFETIME: Duration = Duration::from_secs(120);

pub(crate) struct Login {
    password: String,
    user: String,
    /// The name in the prompt. An SSH alias stands for another host name.
    host: Arc<OnceLock<String>>,
    expires: Instant,
}

impl Login {
    pub fn prepare(
        cmd: &mut Launch,
        server: &Server,
        password: String,
        ctx: &egui::Context,
    ) -> Self {
        // Try the typed password before keys can use up the server's attempts.
        cmd.args.splice(
            0..0,
            [
                "-oPasswordAuthentication=yes".into(),
                "-oPreferredAuthentications=password,keyboard-interactive,publickey,gssapi-with-mic"
                    .into(),
            ],
        );
        let host = Arc::new(OnceLock::new());
        if let Ok(args) = server.client_args(crate::connection::Protocol::Ssh) {
            let (host, ctx) = (host.clone(), ctx.clone());
            std::thread::spawn(move || {
                if let Some(name) = resolve(&args) {
                    let _ = host.set(name);
                    ctx.request_repaint();
                }
            });
        }
        Self {
            password,
            user: server.user.clone(),
            host,
            expires: Instant::now() + LIFETIME,
        }
    }
}

fn resolve(args: &[String]) -> Option<String> {
    let mut command = std::process::Command::new(crate::connection::Protocol::Ssh.program());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .arg("-G")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let config = String::from_utf8(output.stdout).ok()?;
    prompt_host(&config)
}

/// The host that OpenSSH names in its prompts, from the output of `ssh -G`.
/// None behind a jump host or proxy, which could imitate the prompt of the target.
fn prompt_host(config: &str) -> Option<String> {
    let value = |key| {
        config
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .filter(|value| *value != "none")
    };
    if value("proxyjump ").is_some() || value("proxycommand ").is_some() {
        return None;
    }
    value("hostkeyalias ")
        .or_else(|| value("hostname "))
        .map(str::to_owned)
}

/// Whether OpenSSH asks for the password of exactly this account, not for a
/// one-time code or a new password.
fn asks(line: &str, user: &str, host: &str) -> bool {
    let line = line.trim_end();
    if line == format!("{user}@{host}'s password:") {
        return true;
    }
    line.strip_prefix(&format!("({user}@{host}) "))
        .is_some_and(|prompt| {
            let prompt = prompt.to_lowercase();
            matches!(prompt.as_str(), "password:" | "密码:" | "密码：")
                || (prompt.starts_with("password for ") && prompt.ends_with(':'))
        })
}

impl Session {
    pub(crate) fn set_login(&mut self, login: Login) {
        self.login = Some(login);
    }

    pub(super) fn answer_login(&mut self) {
        let Some(login) = &self.login else { return };
        let signed_in = self.monitor.as_ref().is_some_and(|m| m.socket().is_some());
        if self.exited() || signed_in || Instant::now() >= login.expires {
            self.login = None;
            return;
        }
        let Some(host) = login.host.get() else { return };
        if !self.hides_typing() || !asks(&self.cursor_line(), &login.user, host) {
            return;
        }
        let mut bytes = std::mem::take(&mut self.login).unwrap().password;
        bytes.push('\r');
        self.enqueue(bytes.into_bytes());
    }

    /// OpenSSH reads a password with echo off and whole lines on. A banner is
    /// printed with echo on, and a remote shell runs with both off.
    #[cfg(unix)]
    fn hides_typing(&self) -> bool {
        use rustix::termios::{LocalModes, tcgetattr};
        self.remote_tty
            .as_ref()
            .and_then(|tty| tcgetattr(tty).ok())
            .is_some_and(|tty| {
                tty.local_modes.contains(LocalModes::ICANON)
                    && !tty.local_modes.contains(LocalModes::ECHO)
            })
    }

    /// A pseudoconsole does not report the mode of its reader.
    #[cfg(windows)]
    fn hides_typing(&self) -> bool {
        true
    }

    fn cursor_line(&self) -> String {
        let term = self.grid.lock();
        let grid = term.grid();
        let cursor = grid.cursor.point;
        let mut start = cursor.line;
        while start > term.topmost_line() && wraps(&grid[start - 1i32][..]) {
            start -= 1i32;
        }
        let mut text = String::new();
        let mut line = start;
        while line <= cursor.line {
            let cells = &grid[line][..];
            let end = if line == cursor.line {
                cursor.column.0
            } else {
                cells.len()
            };
            if !push(&cells[..end], &mut text) {
                return String::new();
            }
            line += 1i32;
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_prompt_of_the_target_is_answered() {
        for line in [
            "pi@node.test's password: ",
            "(pi@node.test) Password: ",
            "(pi@node.test) Password for pi@node: ",
            "(pi@node.test) 密码：",
        ] {
            assert!(asks(line, "pi", "node.test"), "{line}");
        }
        for line in [
            "pi@jump.test's password: ",
            "root@node.test's password: ",
            "note: pi@node.test's password: ",
            "Password: ",
            "(pi@node.test) Verification code: ",
            "(pi@node.test) New password: ",
            "(pi@jump.test) Password: ",
            "Enter passphrase for key '/tmp/key': ",
            "pi@node.test's password: x",
        ] {
            assert!(!asks(line, "pi", "node.test"), "{line}");
        }
    }

    #[test]
    fn a_jump_host_or_proxy_turns_automatic_sign_in_off() {
        let direct = "user pi\nhostname node.test\n";
        assert_eq!(prompt_host(direct).as_deref(), Some("node.test"));
        let alias = format!("{direct}hostkeyalias pinned\nproxycommand none\n");
        assert_eq!(prompt_host(&alias).as_deref(), Some("pinned"));
        for proxy in ["proxyjump gate.test", "proxycommand nc %h %p"] {
            assert_eq!(prompt_host(&format!("{direct}{proxy}\n")), None);
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn openssh_reports_the_jump_host_of_a_session() {
        let mut args = vec!["-F".into(), "/dev/null".into(), "node.test".into()];
        assert_eq!(resolve(&args).as_deref(), Some("node.test"));
        args.splice(0..0, ["-J".into(), "gate.test".into()]);
        assert_eq!(resolve(&args), None);
    }

    #[cfg(unix)]
    fn answered(script: &str) -> (Session, bool) {
        let ctx = egui::Context::default();
        let cmd = Launch {
            env: Vec::new(),
            profile: Default::default(),
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            cwd: std::env::temp_dir(),
        };
        let mut session = Session::spawn(cmd, size(24, 8), &Settings::default(), &ctx).unwrap();
        session.remote_tty = session
            .foreground
            .as_ref()
            .map(|f| f.tty.try_clone().unwrap());
        let host = Arc::new(OnceLock::new());
        host.set("node.test".into()).unwrap();
        session.login = Some(Login {
            password: "sample 密码".into(),
            user: "pi".into(),
            host,
            expires: Instant::now() + LIFETIME,
        });
        let start = Instant::now();
        while !session.text().contains("done") && start.elapsed() < Duration::from_secs(10) {
            session.update_test();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(session.text().contains("done"), "{}", session.text());
        let sent = session.login.is_none();
        (session, sent)
    }

    #[test]
    #[cfg(unix)]
    fn a_wrapped_prompt_gets_the_password_once_without_showing_it() {
        let ask = "printf \"pi@node.test's password: \"; read a;";
        let (session, sent) = answered(&format!(
            "stty -echo; {ask} [ \"$a\" = 'sample 密码' ] && echo; echo match; \
             printf \"pi@node.test's password: \"; stty echo; echo; echo done; sleep 5"
        ));
        let text = session.text();
        assert!(sent && text.contains("match"), "{text}");
        assert!(!text.contains("sample"), "{text}");
    }

    #[test]
    #[cfg(unix)]
    fn a_prompt_in_a_banner_or_a_remote_shell_gets_nothing() {
        for mode in ["stty echo", "stty -echo -icanon"] {
            let (_, sent) = answered(&format!(
                "{mode}; printf \"pi@node.test's password: \"; sleep 1; echo; echo done; sleep 5"
            ));
            assert!(!sent, "{mode}");
        }
    }
}
