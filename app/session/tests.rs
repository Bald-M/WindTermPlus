use super::*;
use std::time::{Duration, Instant};

pub(super) fn shell(script: &str) -> Session {
    profiled_shell(script, Default::default())
}

fn profiled_shell(script: &str, profile: crate::TerminalOptions) -> Session {
    let cmd = Launch {
        env: Vec::new(),
        profile,
        program: "/bin/sh".into(),
        args: vec!["-c".into(), script.into()],
        cwd: std::env::temp_dir(),
    };
    Session::spawn(
        cmd,
        size(80, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap()
}

fn wait(session: &mut Session, until: impl Fn(&Session) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        session.update_test();
        if until(session) {
            return;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    panic!("timed out, got: {:?}", session.text());
}

#[test]
fn real_pty_interactive_input_ansi_unicode_and_exit() {
    let mut s = shell(
        "test -t 0 && test -t 1 || exit 7; printf 'READY\\n'; read -r text; printf '\\033[32m收到 %s\\033[0m\\n' \"$text\"",
    );
    wait(&mut s, |s| s.text().contains("READY"));
    s.input("terminal 你好\r".as_bytes().to_vec());
    wait(&mut s, |s| {
        s.exited() && s.text().contains("收到 terminal 你好")
    });
    assert!(!s.text().contains("[32m"));
}

#[test]
fn output_right_before_exit_survives_a_busy_screen() {
    let mut s = profiled_shell("sleep 0.2; echo last-words", Default::default());
    // The reader cannot parse while a frame is being drawn.
    let frame = s.grid.clone();
    let frame = frame.lock();
    std::thread::sleep(Duration::from_millis(500));
    drop(frame);
    wait(&mut s, |s| s.text().contains("last-words"));
}

#[test]
fn resizing_updates_the_child_tty() {
    let mut s = shell("stty size; read -r text; stty size");
    wait(&mut s, |s| s.text().contains("24 80"));
    s.resize(size(101, 32));
    s.input(b"\r".to_vec());
    wait(&mut s, |s| s.text().contains("32 101"));
}

#[test]
fn paste_preserves_brackets_without_allowing_embedded_end_sequence() {
    assert_eq!(
        paste_bytes("é\r\nb\n", TermMode::empty()),
        "é\rb\r".as_bytes()
    );
    let bytes = paste_bytes("one\x1b[201~\ntwo\x03", TermMode::BRACKETED_PASTE);
    assert_eq!(bytes, b"\x1b[200~one[201~\ntwo\x1b[201~");
}

#[test]
fn a_real_session_can_find_literal_text_in_scrollback() {
    let cmd = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            "printf 'one a.b\\r\\ntwo\\r\\nthree\\r\\n'".into(),
        ],
        cwd: std::env::temp_dir(),
    };
    let mut s = Session::spawn(
        cmd,
        size(30, 2),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut s, Session::exited);
    assert!(s.exited());
    assert!(s.find("a.b", false, false));
    assert_eq!(s.copy().as_deref(), Some("a.b"));
    assert!(s.grid.lock().grid().display_offset() > 0);
    assert!(!s.find("one.*", false, false));
}

#[cfg(target_os = "macos")]
#[test]
fn sftp_roundtrip_through_a_local_subsystem() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("source ' 中文.txt");
    let payload = b"windterm plus\0\xff\r\n";
    std::fs::write(&file, payload).unwrap();
    let cmd = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/usr/bin/sftp".into(),
        args: vec![
            "-F".into(),
            "/dev/null".into(),
            "-D".into(),
            "/usr/libexec/sftp-server".into(),
        ],
        cwd: temp.path().into(),
    };
    let mut client = Session::spawn(
        cmd,
        size(100, 20),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    let arg = crate::input::file_arg(
        file.to_str().unwrap(),
        crate::input::Quoting::Sftp,
        crate::Language::default(),
    )
    .unwrap();
    client
        .input(format!("put {arg} remote.bin\rget remote.bin downloaded.bin\rbye\r").into_bytes());
    wait(&mut client, Session::exited);
    assert!(
        client.exited() && temp.path().join("downloaded.bin").exists(),
        "{}",
        client.text()
    );
    assert_eq!(
        std::fs::read(temp.path().join("downloaded.bin")).unwrap(),
        payload
    );
}

#[cfg(target_os = "macos")]
#[test]
fn interactive_readline_preserves_multibyte_characters() {
    let dir = tempfile::tempdir().unwrap();
    let launch = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/usr/bin/env".into(),
        args: vec![
            format!("HOME={}", dir.path().display()),
            "HISTFILE=/dev/null".into(),
            "INPUTRC=/dev/null".into(),
            "/bin/bash".into(),
            "--noprofile".into(),
            "--norc".into(),
            "-i".into(),
        ],
        cwd: std::env::temp_dir(),
    };
    let mut session = Session::spawn(
        launch,
        size(80, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    session.input("printf 'ok:%s\\n' '中文✓'\rexit\r".as_bytes().to_vec());
    wait(&mut session, Session::exited);
    assert!(
        session.text().contains("ok:中文✓"),
        "interactive UTF-8 input was not preserved"
    );
}

#[test]
fn scrollback_retention_is_bounded_under_heavy_output() {
    let cfg = Settings {
        scrollback: 200,
        ..Settings::default()
    };
    let launch = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            "i=1; while [ $i -le 25000 ]; do echo data-$i; i=$((i+1)); done".into(),
        ],
        cwd: std::env::temp_dir(),
    };
    let mut session =
        Session::spawn(launch, size(66, 24), &cfg, &egui::Context::default()).unwrap();
    wait(&mut session, Session::exited);
    assert_eq!(session.grid.lock().history_size(), 200);
    assert!(session.text().contains("data-25000"));
    assert!(!session.text().contains("data-13000"));
}

#[cfg(target_os = "macos")]
#[test]
fn vim_uses_the_alternate_screen_and_restores_the_shell() {
    let temp = tempfile::tempdir().unwrap();
    let launch=Launch{env:Vec::new(),profile:Default::default(),program:"/bin/sh".into(),args:vec!["-c".into(),r#"export HOME="$PWD"; echo BEFORE; /usr/bin/vim -Nu NONE -n -i NONE -U NONE sample.txt; echo AFTER"#.into()],cwd:temp.path().into()};
    let mut session = Session::spawn(
        launch,
        size(88, 22),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut session, |s| {
        s.mode().contains(TermMode::ALT_SCREEN) && s.text().contains("sample.txt")
    });
    session.input("i第一行\rsecond\x1b:wq\r".as_bytes().to_vec());
    wait(&mut session, Session::exited);
    assert_eq!(
        std::fs::read_to_string(temp.path().join("sample.txt")).unwrap(),
        "第一行\nsecond\n"
    );
    assert!(!session.mode().contains(TermMode::ALT_SCREEN));
    assert!(session.text().contains("BEFORE") && session.text().contains("AFTER"));
    assert!(!session.text().contains("second"));
}

#[test]
fn control_c_interrupts_the_foreground_job() {
    let cmd = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            "trap 'echo INTERRUPTED; exit 0' INT; echo READY; read -r input".into(),
        ],
        cwd: std::env::temp_dir(),
    };
    let mut session = Session::spawn(
        cmd,
        size(66, 20),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    wait(&mut session, |s| s.text().contains("READY"));
    session.input(crate::input::key(
        egui::Key::C,
        egui::Modifiers::CTRL,
        session.mode(),
    ));
    wait(&mut session, Session::exited);
    assert!(session.text().contains("INTERRUPTED"));
}

#[cfg(target_os = "macos")]
#[test]
fn sftp_transfer_form_handles_spaces_globs_and_quotes_literally() {
    use crate::transfer::{Direction, Transfer};
    let temp = tempfile::tempdir().unwrap();
    let src = temp.path().join("file 中文 [1] \"notes\".txt");
    let dst = temp.path().join("out ' 示例.txt");
    let payload = b"SFTP transfer";
    std::fs::write(&src, payload).unwrap();
    let remote = "file [x] quotation ' demo.txt".to_string();
    let put = Transfer {
        direction: Direction::Upload,
        local: src.to_string_lossy().into_owned(),
        remote: remote.clone(),
    };
    let get = Transfer {
        direction: Direction::Download,
        local: dst.to_string_lossy().into_owned(),
        remote: remote.clone(),
    };
    let launch = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/usr/bin/sftp".into(),
        args: vec![
            "-F".into(),
            "/dev/null".into(),
            "-D".into(),
            "/usr/libexec/sftp-server".into(),
        ],
        cwd: temp.path().into(),
    };
    let mut client = Session::spawn(
        launch,
        size(108, 24),
        &Settings::default(),
        &egui::Context::default(),
    )
    .unwrap();
    client.input(
        format!(
            "{}\r{}\rbye\r",
            put.command(crate::Language::English).unwrap(),
            get.command(crate::Language::English).unwrap()
        )
        .into_bytes(),
    );
    wait(&mut client, Session::exited);
    assert!(client.exited() && dst.exists(), "{}", client.text());
    for path in [temp.path().join(remote), dst] {
        assert_eq!(std::fs::read(path).unwrap(), payload);
    }
}

#[test]
fn command_history_joins_wrapped_echoes_and_excludes_hidden_text() {
    let mut session = shell(
        "printf 'test $ echo abcdefghijklmnopqrstuvwxyz\\r\\n100%% complete\\r\\ntest $ \\033[8mhidden\\033[0m\\r\\ntest $ '; read -r value",
    );
    session.resize(size(20, 8));
    wait(&mut session, |s| s.text().contains("complete"));
    let commands = session
        .commands()
        .into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>();
    assert_eq!(commands, ["echo abcdefghijklmnopqrstuvwxyz", "..."]);
}

#[test]
fn terminal_overrides_survive_a_preferences_update_and_do_not_leak_into_another_session() {
    let opts = crate::TerminalOptions {
        wrap: false,
        new_line: true,
        cursor_keys: true,
        separators: Some("=:".into()),
        backspace: crate::KeyAction::Backspace,
        delete: crate::KeyAction::Delete,
        ..Default::default()
    };
    let session = profiled_shell("cat", opts);
    session.reconfigure(&Settings {
        font_size: 18.,
        ..Default::default()
    });
    assert!(!session.mode().contains(TermMode::LINE_WRAP));
    assert!(
        session
            .mode()
            .contains(TermMode::APP_CURSOR | TermMode::LINE_FEED_NEW_LINE)
    );
    assert_eq!(session.grid.lock().semantic_escape_chars(), " \t=:");
    assert_eq!(
        session.key(egui::Key::Backspace, egui::Modifiers::NONE),
        [8]
    );
    assert_eq!(session.key(egui::Key::Delete, egui::Modifiers::NONE), [127]);
    let other = shell("cat");
    let grid = other.grid.lock();
    let separators = grid.semantic_escape_chars();
    for ch in [' ', '\t', '@', '?', ':', ';', '#', '='] {
        assert!(
            separators.contains(ch),
            "missing default word boundary {ch:?}"
        );
    }
    assert!(!separators.contains('/'), "select file paths as a unit");
    drop(grid);
    assert!(other.mode().contains(TermMode::LINE_WRAP));
    assert_eq!(
        other.key(egui::Key::Backspace, egui::Modifiers::NONE),
        [127]
    );
    assert_eq!(
        other.key(egui::Key::Delete, egui::Modifiers::NONE),
        b"\x1b[3~"
    );
}

#[test]
fn the_child_can_override_initial_modes_from_its_first_write() {
    let mut s = profiled_shell(
        r"printf '\033[?7h\033[?1lREADY'; read -r value",
        crate::TerminalOptions {
            wrap: false,
            cursor_keys: true,
            ..Default::default()
        },
    );
    wait(&mut s, |s| s.text().contains("READY"));
    s.reconfigure(&Settings::default());
    assert!(s.mode().contains(TermMode::LINE_WRAP));
    assert!(!s.mode().contains(TermMode::APP_CURSOR));
}

#[test]
fn custom_punctuation_keeps_spaces_as_semantic_selection_boundaries() {
    let mut s = shell("printf 'alpha beta/gamma'; read -r value");
    wait(&mut s, |s| s.text().contains("alpha beta/gamma"));
    s.profile.separators = Some("/".into());
    s.reconfigure(&Settings::default());
    s.grid.lock().selection = Some(Selection::new(
        SelectionType::Semantic,
        Point::new(Line(0), Column(7)),
        Side::Left,
    ));
    assert_eq!(s.copy().as_deref(), Some("beta"));
}

#[test]
fn exit_code_survives_a_full_event_queue() {
    let mut s = shell(r#"i=0; while [ $i -lt 350 ]; do printf '\007'; i=$((i+1)); done; exit 42"#);
    for _ in 0..300 {
        if s.exited() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(s.exited());
    s.update_test();
    assert!(
        s.status(crate::Language::English)
            .as_deref()
            .is_some_and(|v| v.contains("42")),
        "{:?}",
        s.status(crate::Language::English)
    );
}

#[test]
fn clearing_history_keeps_the_times_of_visible_lines() {
    let mut s = shell("i=0; while [ $i -lt 60 ]; do echo line-$i; i=$((i+1)); done; read -r end");
    wait(&mut s, |s| s.text().contains("line-59"));
    let times = |s: &mut Session| {
        let grid = s.grid.clone();
        let mut term = grid.lock();
        let rows = s.lines.observe(&mut term, 24);
        rows.iter().map(|row| row.time).collect::<Vec<_>>()
    };
    let before = times(&mut s);
    std::thread::sleep(Duration::from_millis(5));
    s.clear_history();
    assert!(!s.text().contains("line-1\n"));
    assert_eq!(times(&mut s), before);
}

#[cfg(windows)]
#[test]
fn windows_shell_runs_in_a_pseudoconsole_and_reports_its_exit_code() {
    let dir = std::env::temp_dir();
    let launch = crate::connection::Target::Local(crate::Shell::Cmd, dir, Default::default())
        .launch()
        .unwrap();
    let ctx = egui::Context::default();
    let mut s = Session::spawn(launch, size(80, 24), &Settings::default(), &ctx).unwrap();
    s.input(b"echo WTP-%OS%\r".to_vec());
    wait(&mut s, |s| s.text().contains("WTP-Windows_NT"));
    s.input(b"exit 7\r".to_vec());
    wait(&mut s, |s| {
        s.status(crate::Language::English).as_deref() == Some("Process exited with status 7")
    });
}

#[cfg(windows)]
#[test]
fn windows_program_paths_with_spaces_start_the_intended_program() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("a program.exe");
    std::fs::copy(crate::Shell::Cmd.path(), &program).unwrap();
    let launch = Launch {
        profile: Default::default(),
        program: program.to_string_lossy().into_owned(),
        args: vec!["/k".into(), "echo".into(), "SPACED".into()],
        cwd: dir.path().into(),
        env: Vec::new(),
    };
    let ctx = egui::Context::default();
    let mut s = Session::spawn(launch, size(80, 24), &Settings::default(), &ctx).unwrap();
    wait(&mut s, |s| s.text().contains("SPACED"));
    s.input(b"exit\r".to_vec());
    wait(&mut s, |s| s.exited());
}

#[test]
fn windows_prompts_are_recognized_in_the_command_history() {
    let mut s = shell("printf 'C:\\\\Users>dir /b\\nPS C:\\\\Users> gci\\nx > y\\nEND\\n'");
    wait(&mut s, |s| s.text().contains("END"));
    let commands: Vec<_> = s.commands().into_iter().map(|c| c.1).collect();
    assert_eq!(commands, ["dir /b", "gci", "..."]);
}

#[test]
fn session_log_captures_output_before_internal_cursor_queries_and_excludes_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("capture.log");
    let profile: crate::TerminalOptions = serde_json::from_value(serde_json::json!({
        "logging":{"mode":"All","file":file}
    }))
    .unwrap();
    let mut session = profiled_shell(
        r#"stty -echo; printf '\033]133;A\007ready'; read -r input; printf 'received'"#,
        profile,
    );
    wait(&mut session, |s| s.text().contains("ready"));
    session.input(b"private input\r".to_vec());
    wait(&mut session, |s| s.exited());
    let deadline = Instant::now() + Duration::from_secs(2);
    while !std::fs::read(&file).is_ok_and(|v| v.ends_with(b"received")) && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(std::fs::read(file).unwrap(), b"\x1b]133;A\x07readyreceived");
}
