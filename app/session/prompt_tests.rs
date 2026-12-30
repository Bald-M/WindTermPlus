//! Real shells with a temporary home directory. No personal profile is read.
use super::{prompt::Input, *};
use crate::connection::Launch;
use std::{fs, path::Path, time::Duration};

pub(crate) fn launch(shell: &str, home: &Path, integrated: bool) -> Launch {
    let mut launch = Launch {
        profile: Default::default(),
        program: format!("/bin/{shell}"),
        args: vec!["-l".into()],
        cwd: home.into(),
        env: Vec::new(),
    };
    if integrated {
        integration::prepare(&mut launch, &home.join("integration"));
    }
    launch.env.retain(|(key, _)| key != "WINDTERM_ZDOTDIR");
    launch.env.extend([
        ("HOME".into(), home.to_string_lossy().into_owned()),
        ("HISTFILE".into(), "/dev/null".into()),
        ("INPUTRC".into(), "/dev/null".into()),
        ("BASH_SILENCE_DEPRECATION_WARNING".into(), "1".into()),
    ]);
    launch
}

fn open(shell: &str, home: &Path, integrated: bool) -> Session {
    Session::spawn(
        launch(shell, home, integrated),
        size(80, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap()
}

fn wait(s: &mut Session, what: &str, until: impl Fn(&Session) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline {
        s.update_test();
        if until(s) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{what}: {:?}\n{}", s.console(), s.text());
}

fn line(text: &str) -> impl Fn(&Session) -> bool {
    let text = text.to_owned();
    move |s| matches!(s.console(), Console::Line(i) if i.at_end && i.text == text)
}

fn exercise(shell: &str, integrated: bool) {
    let home = tempfile::tempdir().unwrap();
    // An unfamiliar prompt can only be located through the integration.
    let zsh = if integrated {
        "PROMPT='[%1~] go: '\n"
    } else {
        "PROMPT='test %% '\n"
    };
    let bash = "PS1='test \\$ '\n";
    // macOS turns this on in /etc/zshrc.
    let zsh = format!("setopt combiningchars\n{zsh}");
    fs::write(home.path().join(".zshrc"), zsh).unwrap();
    // A system without these files has not loaded the line editor by the first prompt.
    fs::write(home.path().join(".zshenv"), "unsetopt globalrcs\n").unwrap();
    fs::write(home.path().join(".profile"), bash).unwrap();
    let mut s = open(shell, home.path(), integrated);
    wait(&mut s, "empty prompt", line(""));
    assert!(matches!(s.console(), Console::Line(i) if i.confirmed == integrated));
    s.input("echo 中文e\u{301}".into());
    wait(&mut s, "wide text", line("echo 中文e\u{301}"));
    // A moved cursor is not at the end of the line.
    s.input(b"\x1b[D".to_vec());
    wait(
        &mut s,
        "cursor left",
        |s| matches!(s.console(), Console::Line(line) if !line.at_end),
    );
    s.input(b"\x05\x15".to_vec());
    wait(&mut s, "cleared", line(""));
    let long = format!("echo {}", "abcdefghi ".repeat(12).trim_end());
    s.input(long.clone().into_bytes());
    wait(&mut s, "soft wrap", line(&long));
    s.resize(size(57, 20));
    // Newer versions of bash mark the prompt, but cannot tell where it went.
    wait(&mut s, "resized", |s| {
        line(&long)(s) || (shell == "bash" && integrated && s.console() == Console::Unknown)
    });
    s.input(b"\r".to_vec());
    wait(&mut s, "next prompt", line(""));
    // Silent and canonical reads belong to a program, even inside the shell itself.
    s.input(b"read -s x\r".to_vec());
    wait(&mut s, "silent read", |s| s.console() == Console::Busy);
    // Newer versions of bash report a command just before it starts.
    let start = || std::thread::sleep(Duration::from_millis(200));
    start();
    s.input(b"hunter2".to_vec());
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(s.console(), Console::Busy);
    s.input(b"\r".to_vec());
    wait(&mut s, "after read", line(""));
    s.input(b"/bin/cat\r".to_vec());
    wait(&mut s, "foreground program", |s| {
        s.console() == Console::Busy
    });
    start();
    s.input(b"$ fake\r".to_vec());
    wait(&mut s, "echo", |s| s.text().matches("$ fake").count() == 2);
    assert_eq!(s.console(), Console::Busy);
    s.input(b"\x04".to_vec());
    wait(&mut s, "after cat", line(""));
    s.input(b"/usr/bin/vim -Nu NONE -n -i NONE\r".to_vec());
    wait(&mut s, "vim", |s| s.mode().contains(TermMode::ALT_SCREEN));
    assert_eq!(s.console(), Console::Busy);
    s.input(b"\x1b:q!\r".to_vec());
    wait(&mut s, "after vim", line(""));
    if integrated {
        let dir = home.path().join("a %b 中");
        fs::create_dir(&dir).unwrap();
        s.input(b"cd a*\r".to_vec());
        wait(&mut s, "directory", |s| {
            s.directory().is_some_and(|d| d.ends_with("/a %b 中")) && line("")(s)
        });
        s.input(b"(exit 7)\r".to_vec());
        wait(&mut s, "status", |s| {
            s.last_exit() == Some(7) && line("")(s)
        });
    }
}

#[test]
fn zsh_reports_its_edit_buffer() {
    exercise("zsh", true);
}

#[test]
fn bash_reports_its_prompt() {
    exercise("bash", true);
}

#[test]
fn familiar_prompts_work_without_integration() {
    exercise("zsh", false);
}

#[test]
fn bash_without_integration() {
    exercise("bash", false);
}

#[test]
fn zsh_keeps_the_users_own_startup_files_and_directory() {
    let home = tempfile::tempdir().unwrap();
    let custom = home.path().join("cfg");
    fs::create_dir(&custom).unwrap();
    fs::write(home.path().join(".zshenv"), "ZDOTDIR=$HOME/cfg\nFROM=env\n").unwrap();
    fs::write(
        custom.join(".zshrc"),
        "PROMPT='%% '\nprecmd() { USER_HOOK=$? }\nzle-line-init() { INIT=yes }\nzle -N zle-line-init\n",
    )
    .unwrap();
    let mut s = open("zsh", home.path(), true);
    wait(&mut s, "prompt", line(""));
    s.input(b"(exit 3)\r".to_vec());
    wait(&mut s, "exit", |s| s.last_exit() == Some(3));
    s.input(b"echo $FROM:${ZDOTDIR:t}:$USER_HOOK:$INIT:${WINDTERM_ZDOTDIR-none}.\r".to_vec());
    wait(&mut s, "user files", |s| {
        s.text().contains("env:cfg:3:yes:none.")
    });
}

#[test]
fn bash_does_not_pass_the_hook_to_child_processes() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".profile"), "PS1='$ '\n").unwrap();
    let mut s = open("bash", home.path(), true);
    wait(&mut s, "prompt", line(""));
    s.input(b"env | grep -c -e WINDTERM_ -e PROMPT_COMMAND; echo END\r".to_vec());
    wait(&mut s, "clean", |s| s.text().contains("0\nEND"));
}

#[test]
fn a_remote_password_prompt_or_plain_output_is_not_a_command_line() {
    let s = |script: &str| {
        let mut s = super::tests::shell(script);
        // Simulate an SSH client: there is no local shell to inspect.
        s.foreground = None;
        s
    };
    for text in [
        "[sudo] password for demo: ",
        "Password:",
        "mysql> ",
        "postgres=# sel",
        "user@host's password: ",
    ] {
        let mut s = s(&format!("printf '%s' \"{text}\"; sleep 5"));
        wait(&mut s, text, |s| !s.text().trim().is_empty());
        assert_eq!(s.console(), Console::Unknown, "{text}");
    }
    let mut remote = s("printf 'user@host:~$ git sta'; sleep 5");
    wait(&mut remote, "prompt", |s| s.text().contains("sta"));
    assert_eq!(
        remote.console(),
        Console::Line(Input {
            text: "git sta".into(),
            at_end: true,
            confirmed: false,
            edit_cursor: None,
            tab: marks::Tab::Native,
        })
    );
    // A grey suggestion drawn by the remote shell takes precedence over ours.
    let mut hint = s("printf '$ git sta\\033[90mtus\\033[3D'; sleep 5");
    wait(&mut hint, "hint", |s| s.text().contains("status"));
    assert!(matches!(hint.console(), Console::Line(line) if !line.at_end));
}

fn marked(prompt: &str) -> Session {
    super::tests::shell(&format!(
        "printf '\\033]133;A\\007{prompt}\\033]133;B\\007git sta'; sleep 5"
    ))
}

#[test]
fn a_marked_prompt_is_located_unless_it_wraps() {
    for (prompt, expected) in [
        ("[work] go: ".to_owned(), Some("git sta")),
        (format!("{}go: ", "long/path/".repeat(15)), None),
    ] {
        let mut s = marked(&prompt);
        s.foreground = None;
        wait(&mut s, "marks", |s| {
            s.text().contains("git sta") && s.marks.lock().unwrap().column.is_some()
        });
        let text = match s.console() {
            Console::Line(i) => Some(i.text),
            _ => None,
        };
        assert_eq!(text.as_deref(), expected);
        s.resize(size(57, 20));
        assert_eq!(s.console(), Console::Unknown);
    }
}

#[test]
fn a_stale_running_mark_is_not_trusted_without_a_local_shell() {
    let mut s = marked("$ ");
    s.foreground = None;
    wait(&mut s, "marks", line("git sta"));
    // Ctrl+D deletes a character here. It does not end the line.
    s.input(vec![4]);
    assert!(matches!(s.console(), Console::Line(_)));
    s.input(b"\r".to_vec());
    assert_eq!(s.console(), Console::Unknown);
}

#[test]
fn bash_draws_a_wrapped_prompt_correctly() {
    let home = tempfile::tempdir().unwrap();
    let prompt = format!("{}$ ", "p".repeat(100));
    fs::write(home.path().join(".profile"), format!("PS1='{prompt}'\n")).unwrap();
    let mut s = open("bash", home.path(), true);
    wait(&mut s, "prompt", |s| s.text().contains("p$"));
    s.input(b"git sta".to_vec());
    wait(&mut s, "text", |s| s.text().contains("p$ git sta"));
    assert!(!matches!(s.console(), Console::Line(_)));
}

#[test]
fn zsh_reports_a_line_it_cannot_describe() {
    let home = tempfile::tempdir().unwrap();
    // The vi command mode, and startup files that replace the hook lists.
    fs::write(home.path().join(".zshrc"), "PROMPT='%% '\nbindkey -v\n").unwrap();
    let mut s = open("zsh", home.path(), true);
    wait(&mut s, "prompt", line(""));
    s.input(b"git st".to_vec());
    wait(&mut s, "typed", line("git st"));
    s.input(b"\x1b".to_vec());
    wait(&mut s, "command mode", |s| s.console() == Console::Editing);

    fs::write(
        home.path().join(".zshrc"),
        "PROMPT='%% '\nmine() { : }\nprecmd_functions=(mine)\n",
    )
    .unwrap();
    let mut s = open("zsh", home.path(), true);
    wait(&mut s, "prompt", line(""));
    s.input(b"echo done\r".to_vec());
    wait(&mut s, "not stuck", |s| {
        s.text().contains("\ndone") && line("")(s)
    });
}

#[test]
fn correction_widget_checks_the_echo_and_preserves_the_cursor() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join(".zshrc"),
        "PROMPT='%% '\nalias customalias=echo\n",
    )
    .unwrap();
    let mut s = open("zsh", home.path(), true);
    wait(&mut s, "empty", line(""));
    let (commands, names) = s.command_names();
    assert!(commands.split_whitespace().any(|name| name == "grep"));
    assert!(names.split_whitespace().any(|name| name == "customalias"));
    s.input("echo 中文 | grap -v PID".into());
    wait(&mut s, "typed", line("echo 中文 | grap -v PID"));
    s.input(b"\x1b[D".repeat(7));
    wait(
        &mut s,
        "left",
        |s| matches!(s.console(), Console::Line(i) if i.edit_cursor == Some("echo 中文 | grap".len())),
    );
    let Console::Line(old) = s.console() else {
        unreachable!()
    };
    assert!(s.replace_input(
        &old,
        "echo 中文 | grep -v PID",
        "echo 中文 | grep".len(),
        true
    ));
    wait(
        &mut s,
        "preserved suffix",
        |s| matches!(s.console(), Console::Line(i) if i.text == "echo 中文 | grep -v PID" && i.edit_cursor == Some("echo 中文 | grep".len())),
    );
    assert!(!s.replace_input(&old, "stale", 5, false));
    s.input(b"X".to_vec());
    s.input(vec![5]);
    wait(&mut s, "cursor", line("echo 中文 | grepX -v PID"));
}

#[test]
fn correction_restores_the_parent_dictionary_after_a_nested_shell_exits() {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".zshrc"),
        "PROMPT='%% '\nalias -g grap=echo\n",
    )
    .unwrap();
    let mut s = open("zsh", home.path(), true);
    wait(&mut s, "parent", line(""));
    let has = |s: &Session, name: &str| s.command_names().1.split_whitespace().any(|w| w == name);
    assert!(has(&s, "grap"));
    s.input(b"/bin/zsh -dfi\r".to_vec());
    wait(&mut s, "child ready", |s| {
        s.text().contains("zsh -dfi") && s.text().lines().count() >= 2
    });
    s.input(b"alias childonly=echo; source integration/zsh/windterm.zsh\r".to_vec());
    wait(&mut s, "child dictionary", |s| has(s, "childonly"));
    assert!(!has(&s, "grap"));
    s.input(b"exit\r".to_vec());
    wait(&mut s, "parent dictionary", |s| {
        line("")(s) && has(s, "grap")
    });
    assert!(!has(&s, "childonly"));
}

#[test]
fn bash_correction_uses_readline_only_when_it_can_verify_the_buffer() {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".profile"),
        "PS1='test $ '\nPATH=/usr/bin:/bin\n",
    )
    .unwrap();
    let mut launch = launch("bash", home.path(), true);
    if let Ok(bash) = std::env::var("WINDTERM_TEST_BASH") {
        launch.program = bash;
    }
    let mut s = Session::spawn(
        launch,
        size(90, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut s, "bash prompt", line(""));
    s.input(b"echo $BASH_VERSION\r".to_vec());
    wait(&mut s, "version", |s| {
        s.text().contains("release") && line("")(s)
    });
    s.input("echo 中文 | haed -v PDI".into());
    wait(&mut s, "typed", line("echo 中文 | haed -v PDI"));
    let Console::Line(old) = s.console() else {
        unreachable!()
    };
    let new = "echo 中文 | haed -v PID";
    if s.text().contains("\n3.") {
        assert_eq!(old.edit_cursor, None);
        assert!(!s.replace_input(&old, new, new.len(), false));
    } else {
        assert!(s.replace_input(&old, new, new.len(), false));
        wait(&mut s, "Readline replacement", line(new));
        s.input(b"X ".to_vec());
        wait(
            &mut s,
            "preserved cursor",
            line("echo 中文 | haed -v PIDX "),
        );
        s.input(b"\x1b[D".repeat(9));
        wait(&mut s, "Readline in the middle", |s| {
            matches!(s.console(), Console::Line(i)
            if i.edit_cursor == Some("echo 中文 | haed".len()) && i.text == "echo 中文 | haed -v PIDX")
        });
        let Console::Line(original) = s.console() else {
            unreachable!()
        };
        assert!(s.replace_input(
            &original,
            "echo 中文 | head -v PIDX",
            "echo 中文 | head".len(),
            true
        ));
        s.input(b"Y".to_vec());
        s.input(vec![5]);
        wait(
            &mut s,
            "Readline suffix preserved",
            line("echo 中文 | headY -v PIDX "),
        );
        s.input(vec![21]);
        wait(&mut s, "clear", line(""));
        s.input(b"ps aux | grap".to_vec());
        wait(&mut s, "candidate", line("ps aux | grap"));
        let Console::Line(candidate) = s.console() else {
            unreachable!()
        };
        assert!(candidate.tab.allows(false));
        fs::create_dir(home.path().join("graphdemo")).unwrap();
        assert!(s.replace_input(&candidate, "ps aux | grep", "ps aux | grep".len(), true));
        wait(&mut s, "directory wins", line("ps aux | graphdemo/"));
        s.input(b"\x15complete -W chekout-demo git\r".to_vec());
        wait(
            &mut s,
            "custom completer",
            |s| matches!(s.console(), Console::Line(i) if i.text.is_empty() && !i.tab.allows(true)),
        );
        s.input(b"git chekout\t".to_vec());
        wait(&mut s, "custom candidate", line("git chekout-demo "));
        s.input(b"\x15bind '\"\\C-i\":\"CUSTOM\"'\r".to_vec());
        wait(
            &mut s,
            "bound Tab",
            |s| matches!(s.console(), Console::Line(i) if i.text.is_empty() && !i.tab.allows(false) && i.edit_cursor.is_some()),
        );
        s.input(b"grap\t".to_vec());
        wait(&mut s, "custom binding", line("grapCUSTOM"));
    }
}

#[test]
fn a_secret_cut_by_the_requested_rows_is_never_returned() {
    let home = tempfile::tempdir().unwrap();
    let secret = format!("API_KEY={}", "k3y".repeat(60));
    let mut launch = launch("sh", home.path(), false);
    launch.args = vec!["-c".into(), format!("printf '{secret}\nnext'; sleep 5")];
    let mut s = Session::spawn(
        launch,
        size(80, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut s, "output", |s| s.text().contains("next"));
    for rows in 0..6 {
        let text = s.recent_output(rows, |text| crate::ai::safety::redact(&text));
        assert!(!text.contains("k3y"), "{rows}: {text}");
        assert!(text.ends_with("next"), "{rows}: {text}");
    }
}

#[test]
fn clearing_the_history_does_not_expose_the_rest_of_a_secret() {
    let home = tempfile::tempdir().unwrap();
    let secret = format!("API_KEY={}", "k3y".repeat(60));
    let mut launch = launch("sh", home.path(), false);
    let script = format!("printf '{secret}{}next'; sleep 5", "\\n".repeat(22));
    launch.args = vec!["-c".into(), script];
    let mut s = Session::spawn(
        launch,
        size(80, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut s, "output", |s| s.text().contains("next"));
    s.clear_history();
    assert!(s.text().contains("k3y"), "the rest is still on the screen");
    let text = s.recent_output(40, |text| crate::ai::safety::redact(&text));
    assert!(!text.contains("k3y") && text.ends_with("next"), "{text}");
}
