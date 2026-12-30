use super::*;
use crate::{
    AiSettings,
    ai::{
        credentials::Secret,
        mock::{Answer, Mock, content},
    },
    session::Console,
};
use std::path::Path;

/// Longer than the pause before a command may run.
const CONFIRMABLE: Duration = Duration::from_millis(650);

/// A real interactive zsh with the bundled integration and nothing of the user's.
pub(super) fn zsh(home: &Path, ai: AiSettings) -> (Context, TerminalApp) {
    let (ctx, mut app) = desk("/bin/cat", &[], home.into());
    app.cfg.ai = ai;
    app.desk.integration = Some(home.join("integration"));
    replace(&ctx, &mut app, home);
    ready(&ctx, &mut app);
    (ctx, app)
}

fn shell(ctx: &Context, app: &TerminalApp, home: &Path) -> Session {
    // Ubuntu runs compinit from /etc/zsh/zshrc, which leaves Tab to zsh.
    std::fs::write(home.join(".zshenv"), "skip_global_compinit=1\n").unwrap();
    std::fs::write(home.join(".zshrc"), "PROMPT='%% '\nunsetopt beep\n").unwrap();
    let mut launch = Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/bin/zsh".into(),
        args: vec!["-i".into()],
        cwd: home.into(),
    };
    crate::session::integration::prepare(&mut launch, &home.join("integration"));
    launch
        .env
        .push(("WINDTERM_ZDOTDIR".into(), home.to_string_lossy().into()));
    launch
        .env
        .push(("HOME".into(), home.to_string_lossy().into()));
    Session::spawn(launch, size(100, 24), &app.cfg, ctx).unwrap()
}

pub(super) fn replace(ctx: &Context, app: &mut TerminalApp, home: &Path) {
    let session = shell(ctx, app, home);
    let id = app.desk.active_id().unwrap();
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Local(Shell::Zsh, home.into(), Default::default());
    pane.session = Ok(session);
}

fn until(
    ctx: &Context,
    app: &mut TerminalApp,
    what: &str,
    done: impl Fn(&TerminalApp) -> bool,
) -> egui::FullOutput {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let output = window_frame(ctx, app, vec![]);
        if done(app) {
            return output;
        }
        assert!(
            Instant::now() < deadline,
            "timed out: {what}\n{}",
            app.active().map(Session::text).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn line(app: &TerminalApp) -> Option<String> {
    match app.active()?.console() {
        Console::Line(input) => Some(input.text),
        _ => None,
    }
}

pub(super) fn ready(ctx: &Context, app: &mut TerminalApp) {
    until(ctx, app, "prompt", |app| {
        app.settled_line().is_some_and(|l| l.text.is_empty())
    });
}

fn ghost(app: &TerminalApp) -> Option<String> {
    let serial = app.active()?.serial;
    Some(app.suggestions.ghost(serial)?.text.to_owned())
}

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn hit(ctx: &Context, app: &mut TerminalApp, key: Key) {
    window_frame(ctx, app, vec![press(key, Modifiers::NONE)]);
}

fn write(ctx: &Context, app: &mut TerminalApp, text: &str) {
    for c in text.chars() {
        window_frame(ctx, app, vec![Event::Text(c.to_string())]);
    }
}

fn run_line(ctx: &Context, app: &mut TerminalApp, text: &str) {
    write(ctx, app, text);
    until(ctx, app, text, |app| {
        app.settled_line().is_some_and(|l| l.text == text)
    });
    hit(ctx, app, Key::Enter);
    ready(ctx, app);
}

fn open(ctx: &Context, app: &mut TerminalApp) {
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD | Modifiers::COMMAND
    } else {
        Modifiers::CTRL | Modifiers::SHIFT
    };
    window_frame(ctx, app, vec![press(Key::I, modifiers)]);
}

fn ask(ctx: &Context, app: &mut TerminalApp, text: &str) {
    window_frame(ctx, app, vec![Event::Text(text.into())]);
    window_frame(ctx, app, vec![enter()]);
}

fn answer(steps: &[(&str, &str)]) -> String {
    let steps: Vec<_> = steps
        .iter()
        .map(|(c, e)| serde_json::json!({"command": c, "explanation": e}))
        .collect();
    content(&serde_json::json!({ "steps": steps }).to_string())
}

fn configured(mock: &Mock) -> AiSettings {
    AiSettings {
        service: crate::Service::Custom,
        base_url: mock.url.clone(),
        model: "test".into(),
        ..Default::default()
    }
}

fn wait_label(ctx: &Context, app: &mut TerminalApp, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let output = window_frame(ctx, app, vec![]);
        if label_rect(&output, label).is_some() {
            return;
        }
        assert!(Instant::now() < deadline, "missing {label}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn panel(app: &TerminalApp) -> bool {
    app.assistant.is_open()
}

#[test]
fn history_predictions_work_without_a_service() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    run_line(&ctx, &mut app, "echo first-choice");
    run_line(&ctx, &mut app, "echo first-other");
    write(&ctx, &mut app, "echo fi");
    let output = until(&ctx, &mut app, "ghost", |app| ghost(app).is_some());
    assert_eq!(ghost(&app).as_deref(), Some("rst-other"));
    // The ghost is painted, but it is neither in the grid nor in the shell's line.
    assert!(label_rect(&output, "1/2").is_some());
    assert_eq!(line(&app).as_deref(), Some("echo fi"));

    window_frame(&ctx, &mut app, vec![press(Key::ArrowDown, Modifiers::ALT)]);
    assert_eq!(ghost(&app).as_deref(), Some("rst-choice"));
    window_frame(&ctx, &mut app, vec![press(Key::ArrowUp, Modifiers::ALT)]);
    assert_eq!(ghost(&app).as_deref(), Some("rst-other"));

    // Escape hides it until the line changes, and is not sent to the shell.
    hit(&ctx, &mut app, Key::Escape);
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(ghost(&app), None);
    write(&ctx, &mut app, "r");
    until(&ctx, &mut app, "ghost", |app| ghost(app).is_some());

    // Tab takes all of it without running it, Right does the same.
    let before = app.active().unwrap().text().matches("first-other").count();
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "accept", |app| {
        line(app).as_deref() == Some("echo first-other")
    });
    let after = app.active().unwrap().text().matches("first-other").count();
    assert_eq!(after, before + 1);
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    write(&ctx, &mut app, "echo first-c");
    until(&ctx, &mut app, "ghost", |app| ghost(app).is_some());
    hit(&ctx, &mut app, Key::ArrowRight);
    until(&ctx, &mut app, "accept", |app| {
        line(app).as_deref() == Some("echo first-choice")
    });
}

#[test]
fn tab_completes_natively_without_a_suggestion_and_when_the_assistant_is_off() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("uniquefile"), "").unwrap();
    for enabled in [true, false] {
        let (ctx, mut app) = zsh(home.path(), Default::default());
        run_line(&ctx, &mut app, "ls uniquef-old");
        app.cfg.ai.enabled = enabled;
        write(&ctx, &mut app, if enabled { "ls -d un" } else { "ls un" });
        let typed = if enabled { "ls -d un" } else { "ls un" };
        until(&ctx, &mut app, typed, |app| {
            line(app).as_deref() == Some(typed)
        });
        assert_eq!(ghost(&app), None);
        hit(&ctx, &mut app, Key::Tab);
        until(&ctx, &mut app, "completion", |app| {
            line(app).is_some_and(|l| l.contains("uniquefile"))
        });
        if !enabled {
            open(&ctx, &mut app);
            assert!(!panel(&app));
        }
    }
}

#[test]
fn names_in_the_terminal_complete_the_last_argument() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("aadc"), "").unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    run_line(&ctx, &mut app, "touch aabc");
    run_line(&ctx, &mut app, "ls -l");
    // A local name must exist, so this one never takes Tab from the shell.
    run_line(&ctx, &mut app, "echo aabzz");
    write(&ctx, &mut app, "cat aab");
    until(&ctx, &mut app, "ghost", |app| ghost(app).is_some());
    assert_eq!(ghost(&app).as_deref(), Some("c"));
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "accept", |app| {
        line(app).as_deref() == Some("cat aabc")
    });
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);

    // Files on a remote host cannot be checked. The latest name comes first.
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(Protocol::Ssh, Default::default());
    write(&ctx, &mut app, "cat aab");
    until(&ctx, &mut app, "remote ghost", |app| ghost(app).is_some());
    assert_eq!(ghost(&app).as_deref(), Some("zz"));
    window_frame(&ctx, &mut app, vec![press(Key::ArrowDown, Modifiers::ALT)]);
    assert_eq!(ghost(&app).as_deref(), Some("c"));
}

#[test]
fn removed_files_are_not_suggested_until_they_are_back() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(Protocol::Ssh, Default::default());
    let expect = |app: &mut TerminalApp, text: &str, expected: Option<&str>| {
        write(&ctx, app, text);
        until(&ctx, app, text, |app| {
            app.settled_line().is_some_and(|l| l.text == text)
        });
        // The echo may have arrived after that frame looked for a suggestion.
        window_frame(&ctx, app, vec![]);
        assert_eq!(ghost(app).as_deref(), expected, "{text}");
        window_frame(&ctx, app, vec![press(Key::U, Modifiers::CTRL)]);
        ready(&ctx, app);
    };
    run_line(&ctx, &mut app, "touch aabc aadc");
    run_line(&ctx, &mut app, "ls -l");
    run_line(&ctx, &mut app, "rm -rf aadc");
    // Neither the old command nor the old listing brings the name back.
    expect(&mut app, "rm -rf aa", Some("bc"));
    expect(&mut app, "cat aad", None);
    // The command that created it still makes sense.
    expect(&mut app, "touch aa", Some("bc aadc"));
    // The history remembers after the screen is cleared.
    run_line(&ctx, &mut app, "clear");
    expect(&mut app, "rm -rf aad", None);
    run_line(&ctx, &mut app, "touch aadc");
    expect(&mut app, "rm -rf aa", Some("dc"));
}

#[test]
fn hidden_input_and_full_screen_programs_get_no_suggestions() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, content(r#"{"commands":["secret-value-x"]}"#)));
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            cloud_prediction: true,
            delay: 100,
            ..configured(&mock)
        },
    );
    run_line(&ctx, &mut app, "echo secret-echo");
    let asked = mock.count();
    for (start, inside) in [
        ("read -s x", None),
        ("cat", None),
        ("/usr/bin/vim -Nu NONE -n -i NONE", Some("~")),
    ] {
        write(&ctx, &mut app, start);
        until(&ctx, &mut app, start, |app| {
            line(app).as_deref() == Some(start)
        });
        // Stop here rather than let the pause ask the model about this line.
        hit(&ctx, &mut app, Key::Enter);
        until(&ctx, &mut app, "busy", |app| {
            app.active().unwrap().console() == Console::Busy
                && inside.is_none_or(|s| app.active().unwrap().text().contains(s))
        });
        let asked = mock.count();
        if inside.is_none() {
            write(&ctx, &mut app, "echo se");
        }
        let rest = Instant::now() + Duration::from_millis(400);
        while Instant::now() < rest {
            window_frame(&ctx, &mut app, vec![]);
            assert_eq!(ghost(&app), None, "{start}");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(mock.count(), asked, "{start}");
        // The prefix belongs to the program too.
        window_frame(&ctx, &mut app, vec![Event::Text("#".into())]);
        assert!(!panel(&app));
        if inside.is_some() {
            window_frame(&ctx, &mut app, vec![Event::Text(":q!".into()), enter()]);
        } else {
            window_frame(&ctx, &mut app, vec![press(Key::C, Modifiers::CTRL)]);
        }
        ready(&ctx, &mut app);
    }
    let _ = asked;
    // What was typed into those programs is not remembered as a command.
    let serial = app.active().unwrap().serial;
    assert!(
        app.suggestions
            .recent(serial)
            .all(|c| c.starts_with("echo secret-echo")
                || c.starts_with("read")
                || c == "cat"
                || c.starts_with("/usr"))
    );
}

#[test]
fn a_request_is_previewed_and_tab_inserts_it_without_running() {
    let home = tempfile::tempdir().unwrap();
    let mock =
        Mock::start(|_| Answer::Json(200, answer(&[("mkdir -p opt/test1", "创建目录 test1。")])));
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    app.assistant
        .vault
        .set(&mock.url, &Secret::new("sk-test-key").unwrap())
        .unwrap();
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "在opt创建目录test1");
    wait_label(&ctx, &mut app, "创建目录 test1。");
    wait_label(&ctx, &mut app, "mkdir -p opt/test1");
    // Neither the request nor the result has reached the shell.
    assert_eq!(line(&app).as_deref(), Some(""));
    assert!(!app.active().unwrap().text().contains("test1"));
    {
        let requests = mock.requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].authorization.as_deref(),
            Some("Bearer sk-test-key")
        );
        let home = home.path().to_string_lossy();
        assert!(!requests[0].body.contains(&*home) && !requests[0].body.contains("shared"));
    }
    hit(&ctx, &mut app, Key::Tab);
    assert!(!panel(&app));
    until(&ctx, &mut app, "insert", |app| {
        line(app).as_deref() == Some("mkdir -p opt/test1")
    });
    std::thread::sleep(Duration::from_millis(100));
    assert!(!home.path().join("opt").exists());
    // The terminal has the keyboard again, and Enter is the user's decision.
    hit(&ctx, &mut app, Key::Enter);
    let made = home.path().join("opt/test1");
    until(&ctx, &mut app, "directory", |_| made.is_dir());
}

#[test]
fn risky_commands_need_a_second_confirmation() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("victim"), "").unwrap();
    let mock = Mock::start(|_| Answer::Json(200, answer(&[("rm victim", "删除文件。")])));
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    // The prefix opens the panel on an empty line and is not typed.
    window_frame(&ctx, &mut app, vec![Event::Text("#".into())]);
    assert!(panel(&app));
    ask(&ctx, &mut app, "删除 victim");
    wait_label(&ctx, &mut app, "删除文件。");
    let warning = format!("{} 高风险：删除数据", egui_phosphor::regular::WARNING);
    wait_label(&ctx, &mut app, &warning);
    std::thread::sleep(CONFIRMABLE);
    hit(&ctx, &mut app, Key::Enter);
    hit(&ctx, &mut app, Key::Enter);
    wait_label(&ctx, &mut app, "请核对命令，再次按回车确认执行");
    assert!(panel(&app) && home.path().join("victim").exists());
    assert_eq!(line(&app).as_deref(), Some(""));
    std::thread::sleep(CONFIRMABLE);
    // Changing the command withdraws the confirmation.
    window_frame(&ctx, &mut app, vec![Event::Text(" -f".into())]);
    hit(&ctx, &mut app, Key::Enter);
    assert!(panel(&app));
    std::thread::sleep(CONFIRMABLE);
    // Holding Enter down is not a decision.
    let mut held = enter();
    if let Event::Key { repeat, .. } = &mut held {
        *repeat = true;
    }
    window_frame(&ctx, &mut app, vec![held]);
    assert!(panel(&app) && home.path().join("victim").exists());
    hit(&ctx, &mut app, Key::Enter);
    let victim = home.path().join("victim");
    until(&ctx, &mut app, "removed", |_| !victim.exists());
    assert!(!panel(&app));
}

#[test]
fn a_command_is_never_joined_to_typed_text_or_run_unseen() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, answer(&[("mkdir made", "创建目录。")])));
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    let made = home.path().join("made");
    // An input method may commit the prefix and the request at once.
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Ime(ImeEvent::Commit("#创建目录".into()))],
    );
    assert!(panel(&app));
    window_frame(&ctx, &mut app, vec![]);
    hit(&ctx, &mut app, Key::Enter);
    wait_label(&ctx, &mut app, "创建目录。");
    // An impatient second Enter was meant for the request.
    hit(&ctx, &mut app, Key::Enter);
    assert!(panel(&app));
    hit(&ctx, &mut app, Key::Escape);
    assert_eq!(line(&app).as_deref(), Some(""));

    write(&ctx, &mut app, "echo left");
    until(&ctx, &mut app, "typed", |app| {
        line(app).as_deref() == Some("echo left")
    });
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "创建目录");
    wait_label(&ctx, &mut app, "创建目录。");
    std::thread::sleep(CONFIRMABLE);
    for key in [Key::Tab, Key::Enter] {
        hit(&ctx, &mut app, key);
        wait_label(&ctx, &mut app, "请先清空命令行中已有的内容");
        assert_eq!(line(&app).as_deref(), Some("echo left"));
    }
    assert!(panel(&app) && !made.exists());
}

#[test]
fn an_unrecognized_program_gets_no_text_without_a_second_key() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, answer(&[("echo from-model", "输出。")])));
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "printf 'db=# '; cat"],
        home.path().into(),
    );
    app.cfg.ai = configured(&mock);
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(
        Protocol::Ssh,
        crate::connection::Server {
            host: "a.test".into(),
            ..Default::default()
        },
    );
    app.desk
        .panes
        .get_mut(&id)
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .forget_shell();
    until(&ctx, &mut app, "prompt", |app| {
        app.active().unwrap().text().contains("db=#")
    });
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "输出");
    wait_label(&ctx, &mut app, "输出。");
    hit(&ctx, &mut app, Key::Tab);
    wait_label(
        &ctx,
        &mut app,
        "无法确认终端正在等待命令。请核对终端后再次按 Tab 插入",
    );
    std::thread::sleep(CONFIRMABLE);
    // Agreeing to insert is not agreeing to run.
    hit(&ctx, &mut app, Key::Enter);
    assert!(panel(&app) && !app.active().unwrap().text().contains("from-model"));
    hit(&ctx, &mut app, Key::Tab);
    std::thread::sleep(CONFIRMABLE);
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "insert", |app| {
        app.active().unwrap().text().contains("from-model")
    });
}

#[test]
fn steps_run_one_at_a_time() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| {
        Answer::Json(
            200,
            answer(&[("mkdir one", "第一。"), ("mkdir one/two", "第二。")]),
        )
    });
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "两层目录");
    wait_label(&ctx, &mut app, "第一。");
    std::thread::sleep(CONFIRMABLE);
    hit(&ctx, &mut app, Key::Enter);
    let dir = home.path().join("one");
    until(&ctx, &mut app, "first step", |_| dir.is_dir());
    wait_label(&ctx, &mut app, "第二。");
    ready(&ctx, &mut app);
    // The terminal has the keyboard, so this Enter only gives a new prompt. Wait
    // to see it: a late report about the old one looks the same.
    hit(&ctx, &mut app, Key::Enter);
    until(&ctx, &mut app, "third prompt", |app| {
        let text = app.active().unwrap().text();
        text.lines().filter(|l| l.starts_with('%')).count() == 3
    });
    ready(&ctx, &mut app);
    assert!(!dir.join("two").exists() && panel(&app));
    open(&ctx, &mut app);
    hit(&ctx, &mut app, Key::Enter);
    until(&ctx, &mut app, "second step", |_| dir.join("two").is_dir());
    assert!(!panel(&app));
}

#[test]
fn a_command_refused_by_a_busy_shell_can_be_run_again() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, answer(&[("mkdir made", "创建目录。")])));
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    // The next prompt takes a while.
    run_line(&ctx, &mut app, "precmd() { sleep 1 }");
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "创建目录");
    wait_label(&ctx, &mut app, "创建目录。");
    std::thread::sleep(CONFIRMABLE);
    app.active().unwrap().input(b"\r".to_vec());
    until(&ctx, &mut app, "busy", |app| {
        app.active().unwrap().console() == Console::Busy
    });
    hit(&ctx, &mut app, Key::Enter);
    wait_label(&ctx, &mut app, "终端中的程序仍在运行，请等待命令提示符");
    let made = home.path().join("made");
    assert!(panel(&app) && !made.exists());
    until(&ctx, &mut app, "prompt", |app| {
        line(app).as_deref() == Some("")
    });
    hit(&ctx, &mut app, Key::Enter);
    until(&ctx, &mut app, "directory", |_| made.is_dir());
}

#[test]
fn escape_cancels_a_request_and_returns_to_the_terminal() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Hang);
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "slow");
    wait_label(&ctx, &mut app, "正在生成…");
    hit(&ctx, &mut app, Key::Escape);
    assert!(!panel(&app));
    write(&ctx, &mut app, "echo back");
    until(&ctx, &mut app, "typing", |app| {
        line(app).as_deref() == Some("echo back")
    });
}

#[test]
fn late_answers_never_reach_another_session() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| {
        Answer::Slow(
            Duration::from_millis(300),
            answer(&[("echo late-answer", "迟到。")]),
        )
    });
    let (ctx, mut app) = zsh(home.path(), configured(&mock));
    let first = app.desk.active_id().unwrap();
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "x");
    wait_label(&ctx, &mut app, "正在生成…");
    let second = open_main_with_cat(&ctx, &mut app, home.path());
    assert!(second != first && !panel(&app));
    let rest = Instant::now() + Duration::from_millis(600);
    while Instant::now() < rest {
        window_frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!panel(&app));
    app.run(&ctx, Command::Focus(first));
    window_frame(&ctx, &mut app, vec![]);
    assert!(!panel(&app));

    // Reconnecting the same pane starts a new session as well.
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "x");
    wait_label(&ctx, &mut app, "正在生成…");
    replace(&ctx, &mut app, home.path());
    window_frame(&ctx, &mut app, vec![]);
    assert!(!panel(&app));
    for pane in app.desk.panes.values() {
        assert!(
            !pane
                .session
                .as_ref()
                .unwrap()
                .text()
                .contains("late-answer")
        );
    }
}

#[test]
fn service_failures_leave_the_terminal_working() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(503, "{}".into()));
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            cloud_prediction: true,
            delay: 100,
            ..configured(&mock)
        },
    );
    write(&ctx, &mut app, "echo ok");
    let deadline = Instant::now() + Duration::from_secs(5);
    while mock.count() == 0 && Instant::now() < deadline {
        window_frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(mock.count(), 1);
    // Wait for the failure, after which the service is left alone for a while.
    until(&ctx, &mut app, "failure", |app| app.suggestions.is_paused());
    write(&ctx, &mut app, "-again");
    let rest = Instant::now() + Duration::from_millis(400);
    while Instant::now() < rest {
        window_frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(mock.count(), 1);
    hit(&ctx, &mut app, Key::Enter);
    ready(&ctx, &mut app);
    assert!(app.active().unwrap().text().contains("\nok-again"));
    write(&ctx, &mut app, "echo ok");
    until(&ctx, &mut app, "history", |app| {
        ghost(app).as_deref() == Some("-again")
    });
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    open(&ctx, &mut app);
    ask(&ctx, &mut app, "x");
    wait_label(&ctx, &mut app, "重试");
}

#[test]
fn realtime_predictions_send_only_the_line_unless_context_is_shared() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, content(r#"{"commands":["docker ps --all"]}"#)));
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            cloud_prediction: true,
            delay: 100,
            ..configured(&mock)
        },
    );
    write(&ctx, &mut app, "docker p");
    until(&ctx, &mut app, "model ghost", |app| {
        ghost(app).as_deref() == Some("s --all")
    });
    {
        let requests = mock.requests.lock().unwrap();
        let body: serde_json::Value = serde_json::from_str(&requests.last().unwrap().body).unwrap();
        let user: serde_json::Value =
            serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(user["input"], "docker p");
        assert!(user["environment"].get("shared").is_none(), "{user}");
    }
    // Typing on discards the model's answer for the old line.
    write(&ctx, &mut app, "x");
    until(&ctx, &mut app, "typed", |app| {
        line(app).as_deref() == Some("docker px")
    });
    assert_eq!(ghost(&app), None);
}

#[test]
fn history_is_kept_apart_by_target() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    let remote = |host: &str| {
        Target::Remote(
            Protocol::Ssh,
            Server {
                host: host.into(),
                ..Default::default()
            },
        )
    };
    app.suggestions
        .record(u64::MAX, &remote("one.test"), "deploy production");
    write(&ctx, &mut app, "deploy");
    until(&ctx, &mut app, "typed", |app| {
        app.settled_line().is_some_and(|l| l.text == "deploy")
    });
    assert_eq!(ghost(&app), None);
    let id = app.desk.active_id().unwrap();
    for (host, expected) in [("two.test", None), ("one.test", Some(" production"))] {
        app.desk.panes.get_mut(&id).unwrap().target = remote(host);
        app.suggestions.reset();
        until(&ctx, &mut app, host, |app| {
            app.settled_line().is_some_and(|l| l.text == "deploy")
        });
        assert_eq!(ghost(&app).as_deref(), expected, "{host}");
    }
}

#[test]
fn keys_go_to_the_vault_and_stay_with_their_address() {
    let temp = tempfile::tempdir().unwrap();
    let mock = Mock::start(|r| {
        if r.authorization.as_deref() == Some("Bearer sk-private-value") {
            Answer::Json(200, content("OK"))
        } else {
            Answer::Json(401, "{}".into())
        }
    });
    let (ctx, mut app) = desk("/bin/cat", &[], temp.path().into());
    app.path = Some(temp.path().join("settings.json"));
    app.cfg.start_dir.clear();
    app.cfg.ai = configured(&mock);
    let show = |app: &mut TerminalApp| {
        app.run(&ctx, Command::Settings);
        if let Some(Dialog::Preferences { page, .. }) = &mut app.dialog {
            *page = dialogs::Page::Assistant;
        }
        for _ in 0..3 {
            window_frame(&ctx, app, vec![]);
        }
    };
    show(&mut app);
    click_label(&ctx, &mut app, "本地服务可留空");
    window_frame(&ctx, &mut app, vec![Event::Text("sk-private-value".into())]);
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&output, "sk-private-value").is_none());
    click_label(&ctx, &mut app, "测试连接");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let output = window_frame(&ctx, &mut app, vec![]);
        let done = output.shapes.iter().any(
            |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().starts_with("连接成功")),
        );
        if done {
            break;
        }
        assert!(Instant::now() < deadline, "connection test");
        std::thread::sleep(Duration::from_millis(5));
    }
    click_label(&ctx, &mut app, "应用设置");
    until(&ctx, &mut app, "saved", |app| app.dialog.is_none());
    let key = app.assistant.vault.get(&mock.url).unwrap();
    assert!(key.is_some_and(|k| k.expose() == "sk-private-value"));
    for file in std::fs::read_dir(temp.path()).unwrap().flatten() {
        if let Ok(text) = std::fs::read_to_string(file.path()) {
            assert!(!text.contains("sk-private-value"));
        }
    }

    // Another address has no key, and a key typed for the old one is dropped.
    let asked = mock.count();
    show(&mut app);
    wait_label(&ctx, &mut app, "已保存，输入新值可替换");
    let other = Mock::start(|_| Answer::Json(200, content("OK")));
    click_label(&ctx, &mut app, "已保存，输入新值可替换");
    window_frame(&ctx, &mut app, vec![Event::Text("sk-typed".into())]);
    if let Some(Dialog::Preferences { draft, .. }) = &mut app.dialog {
        draft.ai.base_url = other.url.clone();
    }
    wait_label(&ctx, &mut app, "此地址没有保存的密钥");
    click_label(&ctx, &mut app, "测试连接");
    let deadline = Instant::now() + Duration::from_secs(5);
    while other.count() == 0 && Instant::now() < deadline {
        window_frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(other.requests.lock().unwrap()[0].authorization, None);
    assert_eq!(mock.count(), asked);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn a_remote_shell_is_identified_and_kept_apart_from_local_ones() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let mock = Mock::start(|_| Answer::Json(200, answer(&[("echo from-model", "输出。")])));
    let (ctx, mut app) = desk("/bin/cat", &[], root.into());
    app.cfg.ai = AiSettings {
        share_context: true,
        ..configured(&mock)
    };
    std::fs::write(
        root.join("remote.zsh"),
        crate::session::integration::script("zsh"),
    )
    .unwrap();
    std::fs::write(root.join(".zshrc"), "PROMPT='%% '\nunsetopt beep\n").unwrap();
    // A login shell for the terminal. The identification command runs as sent.
    let folder = root.display();
    std::fs::write(
        root.join("login.sh"),
        format!(
            "if test -t 0; then cd '{folder}'; HOME='{folder}' ZDOTDIR='{folder}' exec /bin/zsh -i; fi\nSHELL=/bin/zsh exec /bin/sh -c \"$SSH_ORIGINAL_COMMAND\"\n"
        ),
    )
    .unwrap();
    let (session, mut sshd, server) = crate::session::openssh_tests::connect(
        root,
        Protocol::Ssh,
        true,
        &format!("/bin/sh '{folder}/login.sh'"),
        &ctx,
    );
    app.suggestions.record(
        u64::MAX,
        &Target::Local(Shell::Zsh, root.into(), Default::default()),
        "echo local-only",
    );
    let id = app.desk.active_id().unwrap();
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Remote(Protocol::Ssh, server.clone());
    pane.session = Ok(session);
    ready(&ctx, &mut app);

    // Without the hooks the prompt is a guess, which is enough for history only.
    assert!(!app.settled_line().unwrap().confirmed);
    run_line(&ctx, &mut app, "echo remote-one");
    write(&ctx, &mut app, "echo ");
    until(&ctx, &mut app, "ghost", |app| ghost(app).is_some());
    let serial = app.active().unwrap().serial;
    let candidates = app.suggestions.ghost(serial).unwrap().position.1;
    assert_eq!(
        (ghost(&app).as_deref(), candidates),
        (Some("remote-one"), 1)
    );
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);

    run_line(&ctx, &mut app, "source ./remote.zsh");
    until(&ctx, &mut app, "hooks", |app| {
        app.settled_line().is_some_and(|l| l.confirmed)
    });
    // The command dictionary belongs to the actual remote shell. A remote
    // alias suppresses the fix, and removing it enables the integrated widget.
    run_line(&ctx, &mut app, "PATH=/usr/bin:/bin; alias grap=echo");
    write(&ctx, &mut app, "grap");
    until(&ctx, &mut app, "remote alias", |app| {
        line(app).as_deref() == Some("grap")
    });
    std::thread::sleep(Duration::from_millis(450));
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&output, "grap → grep").is_none());
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    run_line(&ctx, &mut app, "unalias grap");
    write(&ctx, &mut app, "ps aux | grap");
    wait_label(&ctx, &mut app, "Tab 修复");
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "remote correction", |app| {
        line(app).as_deref() == Some("ps aux | grep")
    });
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    write(&ctx, &mut app, "read -s x");
    until(&ctx, &mut app, "typed", |app| {
        line(app).as_deref() == Some("read -s x")
    });
    hit(&ctx, &mut app, Key::Enter);
    until(&ctx, &mut app, "silent read", |app| {
        app.active().unwrap().console() == Console::Unknown
    });
    hit(&ctx, &mut app, Key::Enter);
    ready(&ctx, &mut app);

    open(&ctx, &mut app);
    ask(&ctx, &mut app, "say hello");
    wait_label(&ctx, &mut app, "输出。");
    {
        let requests = mock.requests.lock().unwrap();
        let body: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
        let user = body["messages"][1]["content"].as_str().unwrap();
        let facts: serde_json::Value = serde_json::from_str(user).unwrap();
        let environment = &facts["environment"];
        assert_eq!(environment["session"], "ssh");
        assert_eq!(environment["shell"], "zsh");
        assert_ne!(environment["operating_system"], "unknown");
        assert!(user.contains("remote-one") && !user.contains("local-only"));
        assert!(!user.contains(&server.host) && !user.contains(&server.user));
    }
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "insert", |app| {
        line(app).as_deref() == Some("echo from-model")
    });
    let _ = sshd.kill();
    let _ = sshd.wait();
}

#[test]
fn model_arrow_fetches_and_selects_without_a_second_click() {
    let temp = tempfile::tempdir().unwrap();
    let mock =
        Mock::start(|_| Answer::Json(200, r#"{"data":[{"id":"first"},{"id":"second"}]}"#.into()));
    let (ctx, mut app) = desk("/bin/cat", &[], temp.path().into());
    app.cfg.ai = configured(&mock);
    app.cfg.ai.service = crate::Service::Anthropic;
    app.cfg.ai.model.clear();
    app.run(&ctx, Command::Settings);
    if let Some(Dialog::Preferences { page, .. }) = &mut app.dialog {
        *page = dialogs::Page::Assistant;
    }
    wait_label(&ctx, &mut app, "获取列表");
    let out = window_frame(&ctx, &mut app, vec![]);
    let arrow = label_rect(&out, "获取列表").unwrap().center() - egui::vec2(52., 0.);
    window_click(&ctx, &mut app, arrow);
    wait_label(&ctx, &mut app, "second");
    click_label(&ctx, &mut app, "second");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "first").is_none());
    assert!(label_rect(&out, "second").is_some());
    window_click(&ctx, &mut app, arrow);
    wait_label(&ctx, &mut app, "first");
    assert_eq!(mock.count(), 1);
    click_label(&ctx, &mut app, "first");
    click_label(&ctx, &mut app, "获取列表");
    wait_label(&ctx, &mut app, "second");
    assert_eq!(mock.count(), 2);
    assert!(
        mock.requests
            .lock()
            .unwrap()
            .iter()
            .all(|request| request.version.is_some())
    );
}

#[test]
fn correction_tab_repairs_only_the_typo_under_the_cursor() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    run_line(&ctx, &mut app, "PATH=/usr/bin:/bin");
    write(&ctx, &mut app, "ps aux | grap");
    until(&ctx, &mut app, "echo", |app| {
        line(app).as_deref() == Some("ps aux | grap")
    });
    wait_label(&ctx, &mut app, "Tab 修复");
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "corrected command", |app| {
        line(app).as_deref() == Some("ps aux | grep")
    });
    assert_eq!(
        app.suggestions.recent(app.active().unwrap().serial).count(),
        1
    );
}

fn click_hint(ctx: &Context, app: &mut TerminalApp, label: &str) {
    wait_label(ctx, app, label);
    let out = window_frame(ctx, app, vec![]);
    let center = label_rect(&out, label).unwrap().center();
    window_frame(ctx, app, vec![Event::PointerMoved(center)]);
    window_click(ctx, app, center);
}

#[test]
fn correction_leaves_prefix_and_filename_completion_to_zsh() {
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("unique-file"), "").unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    run_line(&ctx, &mut app, "PATH=/usr/bin:/bin; alias graphdemo=echo");
    write(&ctx, &mut app, "grap");
    wait_label(&ctx, &mut app, "grap → grep");
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "native command", |app| {
        line(app).is_some_and(|l| l.starts_with("graphdemo"))
    });
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    write(&ctx, &mut app, "echo 中文 | grap uni");
    wait_label(&ctx, &mut app, "grap → grep");
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "native path", |app| {
        line(app).is_some_and(|l| l.starts_with("echo 中文 | grap unique-file"))
    });
    click_hint(&ctx, &mut app, "grap → grep");
    until(&ctx, &mut app, "only the command changed", |app| {
        line(app).is_some_and(|l| l.starts_with("echo 中文 | grep unique-file"))
    });
}

#[test]
fn correction_yields_to_global_aliases_hashes_and_programmable_completion() {
    for (setup, text, hint, completed) in [
        (
            "alias -g graphdemo=echo",
            "ps aux | grap",
            "grap → grep",
            "ps aux | graphdemo",
        ),
        (
            "hash graphdemo=/bin/echo",
            "ps aux | grap",
            "grap → grep",
            "ps aux | graphdemo",
        ),
        (
            "my_tab() { LBUFFER+=CUSTOM }; zle -N expand-or-complete my_tab",
            "ps aux | grap",
            "grap → grep",
            "ps aux | grapCUSTOM",
        ),
        (
            "compctl -k '(chekout-demo)' git",
            "git chekout",
            "chekout → checkout",
            "git chekout-demo",
        ),
    ] {
        let home = tempfile::tempdir().unwrap();
        let (ctx, mut app) = zsh(
            home.path(),
            AiSettings {
                correction_delay: 100,
                ..Default::default()
            },
        );
        run_line(&ctx, &mut app, "PATH=/usr/bin:/bin");
        run_line(&ctx, &mut app, setup);
        write(&ctx, &mut app, text);
        wait_label(&ctx, &mut app, hint);
        let out = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&out, "Tab 修复").is_none(), "{setup}");
        hit(&ctx, &mut app, Key::Tab);
        until(&ctx, &mut app, completed, |app| {
            line(app).is_some_and(|l| l.starts_with(completed))
        });
    }
}

#[test]
fn correction_reserves_native_file_matches_even_if_they_appear_after_the_hint() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    write(&ctx, &mut app, "git chekout");
    wait_label(&ctx, &mut app, "Tab 修复");
    std::fs::write(home.path().join("chekout-demo"), "").unwrap();
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "native completion", |app| {
        line(app).is_some_and(|l| l.starts_with("git chekout-demo"))
    });
    app.active().unwrap().input(vec![21]);
    ready(&ctx, &mut app);
    write(&ctx, &mut app, "git chekout");
    click_hint(&ctx, &mut app, "chekout → checkout");
    until(&ctx, &mut app, "explicit correction", |app| {
        line(app).as_deref() == Some("git checkout")
    });
}

#[test]
fn correction_hint_survives_a_wrapped_pipeline_at_the_top_of_the_screen() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    let text = format!(
        "ps aux | grap -v PID | sort -m -k | head -10 file-{}",
        "x".repeat(180)
    );
    window_frame(&ctx, &mut app, vec![Event::Text(text.clone())]);
    until(&ctx, &mut app, "wrapped input", |app| {
        line(app) == Some(text.clone())
    });
    click_hint(&ctx, &mut app, "grap → grep");
    until(&ctx, &mut app, "wrapped correction", |app| {
        line(app) == Some(text.replace("grap", "grep"))
    });
}

#[test]
fn correction_semantic_changes_need_preview_and_explicit_acceptance() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| {
        Answer::Json(
            200,
            content(r#"{"command":"sort -k 3","explanation":"按第三列排序。"}"#),
        )
    });
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            semantic_check: true,
            delay: 100,
            ..configured(&mock)
        },
    );
    write(&ctx, &mut app, "sort -k");
    click_hint(&ctx, &mut app, "AI 修改建议");
    wait_label(&ctx, &mut app, "按第三列排序。");
    assert_eq!(line(&app).as_deref(), Some("sort -k"));
    click_hint(&ctx, &mut app, "仅替换");
    until(&ctx, &mut app, "replacement", |app| {
        line(app).as_deref() == Some("sort -k 3")
    });
    assert_eq!(
        app.suggestions.recent(app.active().unwrap().serial).count(),
        0
    );
    assert_eq!(mock.count(), 1);
}

#[test]
fn correction_preferences_can_turn_off_tab_without_losing_local_hints() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    app.path = Some(home.path().join("settings.json"));
    app.cfg.start_dir.clear();
    app.run(&ctx, Command::Settings);
    if let Some(Dialog::Preferences { page, .. }) = &mut app.dialog {
        *page = dialogs::Page::Assistant;
    }
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let mut output = window_frame(
        &ctx,
        &mut app,
        vec![
            Event::PointerMoved(egui::pos2(700., 400.)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -1800.),
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for _ in 0..20 {
        output = window_frame(&ctx, &mut app, vec![]);
    }
    assert!(label_rect(&output, "用 Tab 修复拼写错误").is_some());
    click_label(&ctx, &mut app, "用 Tab 修复拼写错误");
    click_label(&ctx, &mut app, "应用设置");
    until(&ctx, &mut app, "saved", |app| app.dialog.is_none());
    assert!(!app.cfg.ai.correction_tab);
    assert!(!app.cfg.ai.semantic_check);
    write(&ctx, &mut app, "git chekout");
    wait_label(&ctx, &mut app, "chekout → checkout");
    assert!(!app.correction_key(Key::Tab, Modifiers::NONE));
}

#[test]
fn correction_escape_and_stale_keys_cannot_apply_a_fix() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            correction_delay: 100,
            ..Default::default()
        },
    );
    write(&ctx, &mut app, "git chekout");
    wait_label(&ctx, &mut app, "Tab 修复");
    assert!(!app.correction_key(Key::Tab, Modifiers::SHIFT));
    assert!(!app.correction_key(Key::Tab, Modifiers::CTRL));
    assert!(!app.correction_key(Key::ArrowRight, Modifiers::NONE));
    assert!(!app.correction_key(Key::Enter, Modifiers::NONE));
    let session = app.active().unwrap();
    let count = session.inputs.get();
    hit(&ctx, &mut app, Key::Escape);
    assert_eq!(app.active().unwrap().inputs.get(), count);
    std::thread::sleep(Duration::from_millis(150));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "Tab 修复").is_none());
    assert!(!app.correction_key(Key::Tab, Modifiers::NONE));
    write(&ctx, &mut app, "t");
    hit(&ctx, &mut app, Key::Backspace);
    wait_label(&ctx, &mut app, "Tab 修复");
    app.active().unwrap().input(b"X".to_vec());
    assert!(!app.correction_key(Key::Tab, Modifiers::NONE));
    until(&ctx, &mut app, "extra edit intact", |app| {
        line(app).as_deref() == Some("git chekoutX")
    });
}

#[test]
fn correction_never_takes_tab_from_history_even_after_dismissing_it() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            correction_delay: 100,
            ..Default::default()
        },
    );
    let pane = app.desk.active().unwrap();
    app.suggestions.record(
        app.active().unwrap().serial,
        &pane.target,
        "git chekout main",
    );
    write(&ctx, &mut app, "git chekout");
    until(&ctx, &mut app, "ghost wins", |app| {
        ghost(app).as_deref() == Some(" main")
    });
    assert!(!app.correction_key(Key::Tab, Modifiers::NONE));
    hit(&ctx, &mut app, Key::Escape);
    std::thread::sleep(Duration::from_millis(180));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "Tab 修复").is_none());
    assert!(!app.correction_key(Key::Tab, Modifiers::NONE));
}

#[test]
fn correction_ignores_private_and_sensitive_input_and_late_responses() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| {
        Answer::Slow(
            Duration::from_millis(300),
            content(r#"{"command":"echo changed"}"#),
        )
    });
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            semantic_check: true,
            delay: 100,
            correction_delay: 100,
            ..configured(&mock)
        },
    );
    for (private, text) in [
        (true, "git chekout"),
        (false, "echo --token sample-value"),
        (false, " echo ignored"),
    ] {
        app.cfg.private_commands = private;
        window_frame(&ctx, &mut app, vec![Event::Text(text.into())]);
        until(&ctx, &mut app, "echo", |app| {
            line(app).as_deref() == Some(text)
        });
        std::thread::sleep(Duration::from_millis(200));
        let out = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&out, "Tab 修复").is_none());
        window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
        ready(&ctx, &mut app);
    }
    assert_eq!(mock.count(), 0);
    write(&ctx, &mut app, "echo test");
    until(&ctx, &mut app, "one request", |_| mock.count() == 1);
    window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
    ready(&ctx, &mut app);
    std::thread::sleep(Duration::from_millis(400));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "AI 修改建议").is_none());
    assert_eq!(line(&app).as_deref(), Some(""));
}

#[test]
fn correction_and_prediction_never_send_misspelled_credential_commands() {
    let home = tempfile::tempdir().unwrap();
    let mock = Mock::start(|_| Answer::Json(200, content(r#"{"command":null,"commands":[]}"#)));
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            semantic_check: true,
            cloud_prediction: true,
            delay: 100,
            correction_delay: 100,
            ..configured(&mock)
        },
    );
    for (spell, private, text) in [
        (true, false, "crul -u demo:sample-value"),
        (false, false, "dokcer login -p sample-value"),
        (false, false, "myslq -psample-value"),
        (true, true, "echo private"),
    ] {
        app.cfg.ai.spell_check = spell;
        app.cfg.private_commands = private;
        window_frame(&ctx, &mut app, vec![Event::Text(text.into())]);
        until(&ctx, &mut app, "input", |app| {
            app.settled_line().is_some_and(|l| l.text == text)
        });
        for _ in 0..12 {
            std::thread::sleep(Duration::from_millis(20));
            window_frame(&ctx, &mut app, vec![]);
        }
        assert_eq!(mock.count(), 0, "{text}");
        window_frame(&ctx, &mut app, vec![press(Key::U, Modifiers::CTRL)]);
        ready(&ctx, &mut app);
    }
    app.cfg.private_commands = false;
    window_frame(&ctx, &mut app, vec![Event::Text("echo public".into())]);
    until(&ctx, &mut app, "prediction and review", |_| {
        mock.count() == 2
    });
}

#[test]
fn correction_enter_submits_the_original_line_and_tab_fixes_a_middle_token() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            correction_delay: 100,
            ..Default::default()
        },
    );
    write(&ctx, &mut app, "git chekout main");
    app.active().unwrap().input(b"\x1b[D".repeat(5));
    wait_label(&ctx, &mut app, "Tab 修复");
    hit(&ctx, &mut app, Key::Tab);
    until(
        &ctx,
        &mut app,
        "cursor on subcommand",
        |app| matches!(app.active().unwrap().console(),Console::Line(i) if i.text == "git checkout main" && i.edit_cursor == Some(12)),
    );
    app.active().unwrap().input(vec![5, 21]);
    ready(&ctx, &mut app);
    run_line(&ctx, &mut app, "PATH=/usr/bin:/bin");
    write(&ctx, &mut app, "grap");
    wait_label(&ctx, &mut app, "Tab 修复");
    hit(&ctx, &mut app, Key::Enter);
    ready(&ctx, &mut app);
    assert!(
        app.active()
            .unwrap()
            .text()
            .contains("command not found: grap")
    );
}

#[test]
fn correction_honors_custom_tab_widgets_and_keeps_the_click_action() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(
        home.path(),
        AiSettings {
            correction_delay: 100,
            ..Default::default()
        },
    );
    run_line(&ctx, &mut app, "bindkey -s '^I' 'USER-TAB'");
    write(&ctx, &mut app, "git chekout");
    wait_label(&ctx, &mut app, "chekout → checkout");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "Tab 修复").is_none());
    hit(&ctx, &mut app, Key::Tab);
    until(&ctx, &mut app, "custom binding", |app| {
        line(app).as_deref() == Some("git chekoutUSER-TAB")
    });
    app.active().unwrap().input(vec![21]);
    ready(&ctx, &mut app);
    write(&ctx, &mut app, "git chekout");
    click_hint(&ctx, &mut app, "chekout → checkout");
    until(&ctx, &mut app, "clicked replacement", |app| {
        line(app).as_deref() == Some("git checkout")
    });
}

#[test]
fn leaving_the_request_ends_an_unfinished_composition() {
    let home = tempfile::tempdir().unwrap();
    let (ctx, mut app) = zsh(home.path(), Default::default());
    open(&ctx, &mut app);
    window_frame(&ctx, &mut app, vec![]);
    let request = ctx.memory(|m| m.focused()).unwrap();
    let preedit = Event::Ime(egui::ImeEvent::Preedit("ni".into()));
    window_frame(&ctx, &mut app, vec![preedit]);
    ctx.memory_mut(|m| m.surrender_focus(request));
    window_frame(&ctx, &mut app, vec![]);
    ctx.memory_mut(|m| m.request_focus(request));
    window_frame(&ctx, &mut app, vec![]);
    assert!(panel(&app));
    window_frame(&ctx, &mut app, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(!panel(&app));
}
