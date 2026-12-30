//! Checks on text that crosses the boundary between a model and a shell.
//!
//! Risk detection is an aid for the person reading the command. A shell offers
//! endless ways to hide an effect, so an empty result is not a guarantee.
use crate::language::UiError;
use regex::Regex;
use std::sync::LazyLock;

const MAX_COMMAND: usize = 4096;

/// Characters that are invisible or can make a command look different from what runs.
pub(crate) fn is_hidden(c: char) -> bool {
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(c,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}'
            | '\u{e000}'..='\u{f8ff}' | '\u{e0000}'..='\u{e0fff}')
}

/// Accept exactly one visible command line, or explain why not.
pub(crate) fn clean(command: &str) -> Result<String, UiError> {
    let command = command.trim_matches([' ', '\t', '\r', '\n']);
    if command.is_empty() {
        return Err(UiError::new("The command is empty", "命令为空"));
    }
    if command.contains(['\n', '\r']) {
        return Err(UiError::new(
            "Blocked a command with unexpected line breaks",
            "已拦截含有异常换行的命令",
        ));
    }
    if command.chars().any(is_hidden) {
        return Err(UiError::new(
            "Blocked a command with control or invisible characters",
            "已拦截含有控制字符或不可见字符的命令",
        ));
    }
    if command.len() > MAX_COMMAND {
        return Err(UiError::new("The command is too long", "命令过长"));
    }
    Ok(command.into())
}

pub(crate) fn asks_for_privileges(request: &str) -> bool {
    let request = request.to_lowercase();
    [
        "sudo",
        "doas",
        "as root",
        "用root",
        "用 root",
        "以root",
        "以 root",
        "root user",
        "root权限",
        "root 权限",
        "root用户",
        "root 用户",
        "root身份",
        "root 身份",
        "admin",
        "superuser",
        "privilege",
        "管理员",
        "提权",
        "特权",
        "超级用户",
    ]
    .iter()
    .any(|word| request.contains(word))
}

/// Remove a plain `sudo` that nobody asked for. Forms with options stay and are flagged.
pub(crate) fn without_sudo(command: &str) -> String {
    static SUDO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
                r"(^|[;&|({]\s*)((?:(?:time|xargs|nohup|then|do|else|\w+=\S*)\s+)*)(?:(?:sudo|doas)\s+)+([\w./~])",
            )
            .unwrap()
    });
    SUDO.replace_all(command, "$1$2$3").into_owned()
}

/// Whether text appears to contain a credential.
pub(crate) fn sensitive(text: &str) -> bool {
    static PATTERNS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?i)(?:pass(?:word|wd|phrase|code)?|pwd|secret|token|credentials?|api[_-]?key|access[_-]?key|",
            r"private[_-]?key|_key|authorization)[\w-]*['\x22]?\s*[=:]\s*['\x22]?[^\s'\x22]",
            r"|--?(?:pass\w*|token|secret|api-?key|access-?key|credentials?)[\w-]*\s+[^\s-]",
            r"|bearer\s+\S|sshpass|://[^/\s:@]*:[^@\s/]+@|-----BEGIN",
            r"|\b(?:sk|rk|pk|ark)-[\w-]{12,}|\bgh[pousr]_\w{16,}|\bgithub_pat_|\bglpat-|\bxox[abeprs]-|\bAKIA[0-9A-Z]{12,}",
            r"|\beyJ[\w-]{10,}\.[\w-]{10,}|密码\s*[=:：]|口令\s*[=:：]",
        ))
        .unwrap()
    });
    // Short options that take a secret, with and without a space.
    static OPTIONS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\s(?:-u|--user)[\s=]*[^\s:]+:\S",
            r"|\spass:\S",
            r"|(?i:\b(?:password|identified\s+by)\s+['\x22])|\|\s*sudo\s.*-S\b|\bhtpasswd\s+-\w*b",
            r"|\s-U\s*\S+%\S",
        ))
        .unwrap()
    });
    if PATTERNS.is_match(text) || OPTIONS.is_match(text) {
        return true;
    }
    // A typo in the executable or subcommand must not defeat filtering for
    // either prediction or review. Only compare names for relevant flags.
    let near = |names: &[&str]| {
        text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
            .filter(|w| !w.is_empty())
            .any(|w| {
                names
                    .iter()
                    .any(|name| super::correction::similar_name(w, name))
            })
    };
    let flag = |prefix: &str| text.split_whitespace().any(|arg| arg.starts_with(prefix));
    (flag("-p")
        && (near(&["login", "sshpass"])
            || (text
                .split_whitespace()
                .any(|arg| arg.starts_with("-p") && arg.len() > 2)
                && near(&["mysql", "mysqldump", "mysqladmin", "mariadb"]))))
        || (flag("-a") && near(&["redis-cli"]))
        || (flag("-P") && near(&["zip"]))
        || (text.contains('|') && flag("-S") && near(&["sudo"]))
        || (text
            .split_whitespace()
            .any(|arg| arg.starts_with('-') && arg.contains('b'))
            && near(&["htpasswd"]))
}

/// Replace every line that may contain a credential.
pub(crate) fn redact(text: &str) -> String {
    // A terminal excerpt may start in a block whose header is outside the window.
    let mut key_block = text
        .find("-----END")
        .is_some_and(|end| !text[..end].contains("-----BEGIN"));
    text.split('\n')
        .map(|line| {
            let hidden = key_block || sensitive(line);
            if line.contains("-----BEGIN") {
                key_block = true;
            }
            if line.contains("-----END") {
                key_block = false;
            }
            if hidden { "[redacted]" } else { line }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Risk {
    Delete,
    Overwrite,
    Permissions,
    Disk,
    Privilege,
    Power,
    Process,
    System,
    Script,
}

impl Risk {
    pub fn label(self, lang: crate::Language) -> &'static str {
        match self {
            Self::Delete => lang.pick("deletes data", "删除数据"),
            Self::Overwrite => lang.pick("overwrites a file", "覆盖文件"),
            Self::Permissions => lang.pick("changes permissions or accounts", "修改权限或账户"),
            Self::Disk => lang.pick("writes to a disk device", "操作磁盘"),
            Self::Privilege => lang.pick("runs with elevated privileges", "提升权限"),
            Self::Power => lang.pick("shuts down or restarts", "关机或重启"),
            Self::Process => lang.pick("ends processes", "结束进程"),
            Self::System => lang.pick("changes services or the network", "修改系统服务或网络"),
            Self::Script => lang.pick("runs generated or downloaded code", "执行动态或下载的代码"),
        }
    }
}

#[derive(Default)]
struct Parsed {
    /// Words of each simple command, and whether it reads from a pipe.
    commands: Vec<(Vec<String>, bool)>,
    /// Files written by a redirection.
    outputs: Vec<String>,
    /// Command substitutions.
    nested: Vec<String>,
}

#[derive(Default)]
struct Lexer {
    parsed: Parsed,
    words: Vec<String>,
    word: Option<String>,
    piped: bool,
    // The next word is a redirection target. `true` if it is written to.
    target: Option<bool>,
}

impl Lexer {
    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }

    fn end_word(&mut self) {
        if let Some(word) = self.word.take() {
            match self.target.take() {
                Some(true) => self.parsed.outputs.push(word),
                Some(false) => (),
                None => self.words.push(word),
            }
        }
    }

    fn end_command(&mut self, pipe: bool) {
        self.end_word();
        self.target = None;
        if !self.words.is_empty() {
            let words = std::mem::take(&mut self.words);
            self.parsed.commands.push((words, self.piped));
        }
        self.piped = pipe;
    }

    fn substitution(&mut self, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        let mut depth = 1;
        let mut inner = String::new();
        for c in chars.by_ref() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => (),
            }
            if depth == 0 {
                break;
            }
            inner.push(c);
        }
        self.parsed.nested.push(inner);
        self.push('$');
    }

    fn dollar(&mut self, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        if chars.next_if_eq(&'(').is_some() {
            self.substitution(chars);
        } else {
            self.push('$');
        }
    }

    fn backtick(&mut self, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
        let inner = chars.by_ref().take_while(|c| *c != '`').collect();
        self.parsed.nested.push(inner);
        self.push('$');
    }

    fn run(mut self, text: &str) -> Parsed {
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(c) = chars.next() {
                        self.push(c);
                    }
                }
                '\'' => {
                    self.word.get_or_insert_default();
                    // Single quotes turn off history expansion, so hide the mark.
                    for c in chars.by_ref().take_while(|c| *c != '\'') {
                        self.push(if c == '!' { '\u{1}' } else { c });
                    }
                }
                '"' => {
                    self.word.get_or_insert_default();
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => {
                                if let Some(c) = chars.next() {
                                    self.push(c);
                                }
                            }
                            '$' => self.dollar(&mut chars),
                            '`' => self.backtick(&mut chars),
                            _ => self.push(c),
                        }
                    }
                }
                '$' => self.dollar(&mut chars),
                '`' => self.backtick(&mut chars),
                // An interactive zsh runs what follows a `#`. Treat it as a command.
                '#' if self.word.is_none() => self.end_command(false),
                '<' | '>' => {
                    // A leading file descriptor number is not an argument.
                    if self
                        .word
                        .as_ref()
                        .is_some_and(|w| w.bytes().all(|b| b.is_ascii_digit()))
                    {
                        self.word = None;
                    }
                    self.end_word();
                    if chars.next_if_eq(&'(').is_some() {
                        self.substitution(&mut chars);
                        continue;
                    }
                    let _ = chars.next_if(|next| c == '>' && *next == '>');
                    let _ = chars.next_if(|c| matches!(c, '|' | '<' | '>'));
                    // `>&file` names a file. The number in `2>&1` is no system path.
                    let _ = chars.next_if_eq(&'&');
                    self.target = Some(c == '>');
                }
                '&' if chars.peek() == Some(&'>') => self.end_word(),
                '|' => {
                    let or = chars.next_if_eq(&'|').is_some();
                    let _ = chars.next_if_eq(&'&');
                    self.end_command(!or);
                }
                ';' | '&' | '\n' | '(' | ')' => self.end_command(false),
                c if c.is_whitespace() => self.end_word(),
                c => self.push(c),
            }
        }
        self.end_command(false);
        self.parsed
    }
}

/// The effects of a command that deserve a second look, sorted and without duplicates.
pub(crate) fn risks(command: &str) -> Vec<Risk> {
    let mut found = Vec::new();
    inspect(command, 0, &mut found);
    found.sort();
    found.dedup();
    found
}

fn inspect(text: &str, depth: usize, found: &mut Vec<Risk>) {
    if depth > 4 || text.replace(' ', "").contains(":|:&") {
        found.push(Risk::Script);
        return;
    }
    let parsed = Lexer::default().run(text);
    for (words, piped) in &parsed.commands {
        command_risks(words, *piped, depth, found);
    }
    for path in &parsed.outputs {
        let device = path.strip_prefix("/dev/");
        if let Some(device) = device {
            if !matches!(device, "null" | "stdout" | "stderr" | "tty") && !device.starts_with("fd/")
            {
                found.push(Risk::Disk);
            }
        } else if system_path(path) {
            found.push(Risk::Overwrite);
        }
    }
    for inner in &parsed.nested {
        inspect(inner, depth + 1, found);
    }
}

fn system_path(path: &str) -> bool {
    [
        "/etc", "/usr", "/bin", "/sbin", "/boot", "/lib", "/var", "/System", "/Library",
        "/private", "/opt", "~/.", "$HOME/.",
    ]
    .iter()
    .any(|root| path.starts_with(root))
}

fn command_risks<'a>(words: &'a [String], piped: bool, depth: usize, found: &mut Vec<Risk>) {
    let mut words = words;
    // Look through wrappers that run another command.
    let (name, args) = loop {
        let Some((first, rest)) = words.split_first() else {
            return;
        };
        let assignment = first.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
        if assignment {
            words = rest;
            continue;
        }
        let name = first.rsplit('/').next().unwrap_or(first).to_lowercase();
        let name = name
            .strip_suffix(".exe")
            .map_or(name.clone(), str::to_owned);
        let with_value: &[&str] = match name.as_str() {
            "sudo" | "doas" => {
                found.push(Risk::Privilege);
                &[
                    "-u",
                    "-g",
                    "-h",
                    "-p",
                    "-C",
                    "-T",
                    "-U",
                    "-D",
                    "-R",
                    "-r",
                    "-t",
                    "--user",
                    "--group",
                    "--host",
                    "--prompt",
                    "--close-from",
                    "--command-timeout",
                    "--other-user",
                    "--chdir",
                    "--chroot",
                    "--role",
                    "--type",
                ]
            }
            "xargs" => &[
                "-I",
                "-n",
                "-P",
                "-L",
                "-s",
                "-d",
                "-a",
                "-E",
                "-J",
                "-R",
                "--max-args",
                "--max-procs",
                "--max-chars",
                "--delimiter",
                "--arg-file",
                "--process-slot-var",
            ],
            "env" => &["-u", "-C", "--unset", "--chdir"],
            "nice" | "ionice" => &[
                "-n",
                "-c",
                "-p",
                "--adjustment",
                "--class",
                "--classdata",
                "--pid",
            ],
            "timeout" | "gtimeout" => &["-s", "-k", "--signal", "--kill-after"],
            "watch" => &["-n", "--interval"],
            "parallel" => &[
                "-j",
                "-n",
                "-N",
                "-I",
                "--jobs",
                "--max-args",
                "--max-replace-args",
            ],
            "flock" => &["-w", "-E", "--timeout", "--wait", "--conflict-exit-code"],
            "stdbuf" => &["-i", "-o", "-e", "--input", "--output", "--error"],
            "time" => &["-f", "-o", "--format", "--output"],
            "exec" => &["-a"],
            "caffeinate" => &["-t", "-w"],
            "nohup" | "command" | "builtin" | "setsid" | "busybox" | "then" | "do" | "else"
            | "elif" | "if" | "while" | "until" | "!" | "{" | "}" | "noglob" | "trap" => &[],
            _ => break (name, rest),
        };
        let options = |mut words: &'a [String]| {
            while let Some((option, rest)) = words.split_first()
                && option.starts_with('-')
            {
                words = rest;
                if with_value.contains(&option.as_str()) {
                    words = words.get(1..).unwrap_or_default();
                }
            }
            words
        };
        words = options(rest);
        if name.ends_with("timeout") || name == "flock" {
            words = options(words.get(1..).unwrap_or_default());
        }
        // `watch`, `trap`, `flock -c` and `env -S` take a command as one quoted word.
        if let Some(script) = words.first()
            && script.contains(' ')
        {
            return inspect(script, depth + 1, found);
        }
    };
    let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_str()));
    let first = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map_or("", String::as_str);
    let short = |flag: char| {
        args.iter()
            .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(flag))
    };
    let mut add = |risk| found.push(risk);
    match name.as_str() {
        _ if name.contains(['$', '*', '?']) => add(Risk::Script),
        // History expansion runs something that is not shown here.
        _ if args.iter().chain([&name]).any(|a| {
            a.strip_prefix('!').is_some_and(|a| {
                a.starts_with(|c: char| c.is_alphanumeric() || "!-?#$".contains(c))
            })
        }) =>
        {
            add(Risk::Script)
        }
        "rm" | "rmdir" | "unlink" | "shred" | "srm" | "del" | "trash" => add(Risk::Delete),
        // Windows commands, for cmd and PowerShell.
        "erase" | "rd" | "remove-item" | "ri" | "clear-content" | "clear-recyclebin" => {
            add(Risk::Delete)
        }
        "diskpart" | "format-volume" | "clear-disk" | "initialize-disk" | "remove-partition" => {
            add(Risk::Disk)
        }
        "icacls" | "cacls" | "takeown" | "set-acl" | "set-executionpolicy" => {
            add(Risk::Permissions)
        }
        "restart-computer" | "stop-computer" => add(Risk::Power),
        "taskkill" | "stop-process" | "spps" => add(Risk::Process),
        "reg"
        | "bcdedit"
        | "stop-service"
        | "set-service"
        | "remove-itemproperty"
        | "set-itemproperty"
            if !has(&["query", "/enum"]) =>
        {
            add(Risk::System)
        }
        "sc" | "net" if has(&["stop", "delete", "config"]) => add(Risk::System),
        "iex" | "invoke-expression" => {
            add(Risk::Script);
            inspect(&args.join(" "), depth + 1, found);
        }
        "cmd" | "powershell" | "pwsh" => {
            let run =
                |a: &String| matches!(a.to_lowercase().as_str(), "/c" | "/k" | "-c" | "-command");
            if let Some(at) = args.iter().position(run) {
                inspect(&args[at + 1..].join(" "), depth + 1, found);
            } else if piped || args.iter().any(|a| a.to_lowercase().starts_with("-e")) {
                add(Risk::Script);
            }
        }
        "find" | "fd" => {
            if has(&["-delete"]) {
                add(Risk::Delete);
            }
            // Each part ends at the next one, so every word is looked at once.
            for part in args
                .split(|arg| {
                    matches!(
                        arg.as_str(),
                        "-exec" | "-execdir" | "-ok" | "-okdir" | "-x" | "-X" | "--exec"
                    )
                })
                .skip(1)
            {
                command_risks(part, false, depth, found);
            }
        }
        "git" => {
            let forced = has(&["--force", "--force-with-lease", "--delete", "--mirror"])
                || short('f')
                || args.iter().any(|a| a.starts_with('+'));
            if has(&["clean"])
                || has(&["--hard"])
                || (has(&["push"]) && forced)
                || (has(&["branch", "tag"]) && (short('D') || short('d') || has(&["--delete"])))
                || (has(&["stash"]) && has(&["drop", "clear"]))
                || has(&["filter-branch", "filter-repo"])
                || (has(&["restore"]) && (!has(&["--staged", "-S"]) || has(&["--worktree", "-W"])))
                || (has(&["checkout"]) && has(&["--", "."]))
            {
                add(Risk::Delete);
            }
        }
        "docker" | "podman" | "nerdctl" | "kubectl" | "helm" | "terraform" | "tofu"
        | "docker-compose" => {
            if has(&[
                "rm",
                "rmi",
                "prune",
                "delete",
                "uninstall",
                "destroy",
                "down",
            ]) {
                add(Risk::Delete);
            }
            if has(&["kill", "stop", "restart"]) {
                add(Risk::Process);
            }
            // Look at the command after the container's name.
            let shell =
                |a: &String| matches!(a.rsplit('/').next(), Some("sh" | "bash" | "ash" | "rm"));
            if has(&["exec", "run"])
                && let Some(at) = args.iter().position(shell)
            {
                command_risks(&args[at..], false, depth, found);
            }
        }
        "apt" | "apt-get" | "yum" | "dnf" | "brew" | "snap" | "zypper" | "apk" | "port" | "npm"
        | "pip" | "pip3"
            if has(&[
                "remove",
                "purge",
                "uninstall",
                "autoremove",
                "del",
                "erase",
                "rm",
            ]) =>
        {
            add(Risk::Delete)
        }
        "pacman" if short('R') => add(Risk::Delete),
        "rsync"
            if args
                .iter()
                .any(|a| a.starts_with("--del") || a == "--remove-source-files") =>
        {
            add(Risk::Delete)
        }
        "crontab" if short('r') => add(Risk::Delete),
        "truncate" => add(Risk::Overwrite),
        "tee" | "cp" | "mv" | "install" | "ln" => {
            if args
                .iter()
                .any(|a| a.starts_with("/dev/") && a != "/dev/null")
            {
                add(Risk::Disk);
            } else if name == "mv" && has(&["/dev/null"]) {
                add(Risk::Delete);
            } else if args.last().is_some_and(|a| system_path(a)) {
                add(Risk::Overwrite);
            }
        }
        "sed" | "perl" | "gsed"
            if args.iter().any(|a| a.starts_with("-i")) && args.iter().any(|a| system_path(a)) =>
        {
            add(Risk::Overwrite)
        }
        "dd" | "fdisk" | "sfdisk" | "cfdisk" | "parted" | "gdisk" | "sgdisk" | "wipefs"
        | "mkswap" | "lvremove" | "vgremove" | "pvremove" | "mdadm" | "cryptsetup" | "zpool"
        | "blkdiscard" | "hdparm" | "format" | "resize2fs" | "umount" => add(Risk::Disk),
        _ if name.starts_with("mkfs") || name.starts_with("newfs") => add(Risk::Disk),
        "mount" if !args.is_empty() && !has(&["-l"]) => add(Risk::Disk),
        "zfs" | "btrfs" if has(&["destroy", "delete"]) => add(Risk::Disk),
        "diskutil" => {
            let verb = first.to_lowercase();
            if !matches!(verb.as_str(), "" | "list" | "info" | "activity") {
                add(Risk::Disk);
            }
        }
        "chmod" | "chown" | "chgrp" | "setfacl" | "chflags" | "chattr" | "visudo" | "csrutil"
        | "spctl" | "setenforce" | "passwd" | "useradd" | "usermod" | "userdel" | "adduser"
        | "deluser" | "groupadd" | "groupdel" | "dscl" | "chsh" => add(Risk::Permissions),
        "su" | "pkexec" | "runas" => add(Risk::Privilege),
        "shutdown" | "reboot" | "halt" | "poweroff" => add(Risk::Power),
        "init" | "telinit" if has(&["0", "6"]) => add(Risk::Power),
        "systemctl" | "service" | "launchctl" | "rc-service" | "loginctl" => {
            if has(&[
                "poweroff",
                "reboot",
                "halt",
                "suspend",
                "hibernate",
                "kexec",
                "emergency",
                "rescue",
            ]) {
                add(Risk::Power);
            } else if has(&[
                "stop",
                "disable",
                "mask",
                "restart",
                "kill",
                "unload",
                "bootout",
                "remove",
                "start",
                "enable",
                "load",
                "bootstrap",
                "isolate",
                "kickstart",
            ]) {
                add(Risk::System);
            }
        }
        "iptables" | "ip6tables" | "nft" | "ufw" | "pfctl" | "firewall-cmd" | "networksetup" => {
            if !has(&["-L", "-S", "list", "status", "-s", "--list-all"]) {
                add(Risk::System);
            }
        }
        "kill" | "killall" | "pkill" | "xkill" => {
            if !has(&["-l", "-0"]) {
                add(Risk::Process);
            }
        }
        "osascript" => add(Risk::Script),
        "eval" => {
            add(Risk::Script);
            inspect(&args.join(" "), depth + 1, found);
        }
        "source" | "." if first.contains('$') => add(Risk::Script),
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "fish" | "csh" | "tcsh" | "ssh" => {
            if name == "ssh" {
                let mut host = false;
                let mut rest = args.iter().peekable();
                while let Some(arg) = rest.next_if(|a| !host || a.starts_with('-')) {
                    if !arg.starts_with('-') {
                        host = true;
                    } else if arg.len() == 2 && "BbcDEeFIiJLlmOopQRSWw".contains(&arg[1..]) {
                        // An option such as `-p 22`, but not `-p22`.
                        rest.next();
                    }
                }
                let remote: Vec<_> = rest.map(String::as_str).collect();
                inspect(&remote.join(" "), depth + 1, found);
                return;
            }
            // Only the options of the shell count. A script can have a `-c` of its own.
            let mut rest = args.iter();
            let (mut inline, mut operand) = (false, None);
            while let Some(arg) = rest.next() {
                match arg.trim_start_matches('-') {
                    "" => {
                        operand = rest.next();
                        break;
                    }
                    "rcfile" | "init-file" => {
                        rest.next();
                    }
                    "login" | "norc" | "noprofile" | "posix" => (),
                    "command" => inline = true,
                    _ if arg.starts_with("--") => (),
                    _ if arg.starts_with(['-', '+']) => {
                        inline |= arg.starts_with('-') && arg.contains('c');
                        // As in `bash -ceuo pipefail 'ls'`.
                        if arg.contains(['o', 'O']) {
                            rest.next();
                        }
                    }
                    _ => {
                        operand = Some(arg);
                        break;
                    }
                }
            }
            if inline {
                if let Some(script) = operand {
                    inspect(script, depth + 1, found);
                }
            } else if first.contains('$')
                || (piped && (matches!(first, "" | "/dev/stdin") || short('s')))
            {
                add(Risk::Script);
            }
        }
        "python" | "python3" | "perl" | "ruby" | "node" | "php" => {
            let inline = has(&["-c", "-e", "-r", "--eval"]);
            if (piped && matches!(first, "" | "-")) || inline {
                add(Risk::Script);
            }
        }
        "mysql" | "mariadb" | "psql" | "sqlite3" | "redis-cli" | "mongosh" | "mongo" => {
            static SQL: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"(?i)\b(?:drop|truncate|delete|flushall|flushdb|update|alter|remove|deleteMany)\b")
                    .unwrap()
            });
            if args.iter().any(|a| SQL.is_match(a)) {
                add(Risk::Delete);
            }
        }
        _ => (),
    }
}
