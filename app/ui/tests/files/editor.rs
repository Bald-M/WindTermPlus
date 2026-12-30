use super::*;
use crate::ui::files::Document;
use crate::{
    AiSettings,
    ai::mock::{Answer, Mock, content},
};

fn text(value: &str) -> String {
    content(&serde_json::json!({ "text": value }).to_string())
}

fn open(mock: &Mock, path: &str, source: &str) -> (Context, TerminalApp) {
    let (ctx, mut app) = desk_without_shell(crate::Language::SimplifiedChinese);
    app.cfg.ai = AiSettings {
        service: crate::Service::Custom,
        base_url: mock.url.clone(),
        model: "test".into(),
        delay: 100,
        editor_prediction: true,
        ..Default::default()
    };
    let (doc, loaded) = Document::sample(&ctx, path);
    app.dialog = Some(Dialog::Document(Box::new(doc)));
    // A new window cannot take the focus in its first frame.
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    loaded.send(Ok(source.into())).unwrap();
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    (ctx, app)
}

fn state(app: &TerminalApp) -> (String, Option<String>) {
    let Some(Dialog::Document(doc)) = &app.dialog else {
        panic!("the editor is closed")
    };
    let (text, ghost) = doc.content();
    (text.into(), ghost.map(str::to_owned))
}

fn press(ctx: &Context, app: &mut TerminalApp, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        let event = Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        window_frame(ctx, app, vec![event]);
    }
}

fn hit(ctx: &Context, app: &mut TerminalApp, key: Key) {
    press(ctx, app, key, Modifiers::NONE);
}

fn command(ctx: &Context, app: &mut TerminalApp, key: Key) {
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD | Modifiers::COMMAND
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    };
    press(ctx, app, key, modifiers);
}

fn type_text(ctx: &Context, app: &mut TerminalApp, text: &str) {
    window_frame(ctx, app, vec![Event::Text(text.into())]);
}

fn until(ctx: &Context, app: &mut TerminalApp, done: impl Fn(&TerminalApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while !done(app) {
        window_frame(ctx, app, vec![]);
        assert!(Instant::now() < deadline, "timed out: {:?}", state(app));
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn wait_label(ctx: &Context, app: &mut TerminalApp, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(6);
    while label_rect(&window_frame(ctx, app, vec![]), label).is_none() {
        assert!(Instant::now() < deadline, "missing {label}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn rest(ctx: &Context, app: &mut TerminalApp) {
    let end = Instant::now() + Duration::from_millis(300);
    while Instant::now() < end {
        window_frame(ctx, app, vec![]);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_code_suggestion_follows_typing_and_tab_accepts_it() {
    let mock = Mock::start(|_| Answer::Json(200, text("ef add(a, b):\n    return a + b")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "\nPASSWORD = 'hunter2'\n");
    // Opening a file sends nothing.
    rest(&ctx, &mut app);
    assert_eq!(mock.count(), 0);
    type_text(&ctx, &mut app, "d");
    until(&ctx, &mut app, |app| state(app).1.is_some());
    {
        let requests = mock.requests.lock().unwrap();
        assert!(requests[0].body.contains("a.py"));
        assert!(!requests[0].body.contains("/srv") && !requests[0].body.contains("hunter2"));
    }
    let frame = window_frame(&ctx, &mut app, vec![Event::Text("ef".into())]);
    let area = |label| label_rect(&frame, label).unwrap();
    // The rows below make room in the same frame.
    assert!(area("2").center().y > area(" add(a, b):\n    return a + b").bottom());
    let (now, ghost) = state(&app);
    assert_eq!(now, "def\nPASSWORD = 'hunter2'\n");
    assert_eq!(ghost.as_deref(), Some(" add(a, b):\n    return a + b"));
    hit(&ctx, &mut app, Key::Tab);
    let accepted = "def add(a, b):\n    return a + b\nPASSWORD = 'hunter2'\n";
    assert_eq!(state(&app), (accepted.into(), None));
    // One undo removes the suggestion and leaves what was typed.
    command(&ctx, &mut app, Key::Z);
    assert_eq!(state(&app).0, "def\nPASSWORD = 'hunter2'\n");
}

#[test]
fn escape_dismisses_a_suggestion_before_it_closes_the_window() {
    let mock = Mock::start(|_| Answer::Json(200, text(" = 1")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    type_text(&ctx, &mut app, "value");
    until(&ctx, &mut app, |app| state(app).1.is_some());
    hit(&ctx, &mut app, Key::Escape);
    assert_eq!(state(&app), ("value".into(), None));
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, "更改尚未保存。").is_none());
    // The editor keeps the keyboard, and Tab indents again.
    hit(&ctx, &mut app, Key::Tab);
    assert_eq!(state(&app).0, "value\t");
    hit(&ctx, &mut app, Key::Escape);
    wait_label(&ctx, &mut app, "更改尚未保存。");
}

#[test]
fn suggestions_stay_off_where_they_are_not_wanted() {
    let mock = Mock::start(|_| Answer::Json(200, text("x")));
    let (ctx, mut app) = open(&mock, "/srv/.env", "");
    type_text(&ctx, &mut app, "NAME=a");
    rest(&ctx, &mut app);
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    type_text(&ctx, &mut app, "token = 'abc");
    rest(&ctx, &mut app);
    // In the middle of a line.
    let (ctx, mut app) = open(&mock, "/srv/a.py", "tail");
    type_text(&ctx, &mut app, "x");
    rest(&ctx, &mut app);
    // While an input method is composing.
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    let events = ["", "zhu"].map(|s| Event::Ime(ImeEvent::Preedit(s.into())));
    window_frame(&ctx, &mut app, vec![Event::Ime(ImeEvent::Enabled)]);
    window_frame(&ctx, &mut app, events.into());
    rest(&ctx, &mut app);
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    app.cfg.ai.editor_prediction = false;
    type_text(&ctx, &mut app, "x = 1");
    rest(&ctx, &mut app);
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    app.cfg.private_commands = true;
    type_text(&ctx, &mut app, "x = 1");
    rest(&ctx, &mut app);
    assert_eq!(mock.count(), 0);
}

#[test]
fn a_failed_suggestion_pauses_requests() {
    let mock = Mock::start(|_| Answer::Json(500, "{}".into()));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "");
    type_text(&ctx, &mut app, "x");
    wait_label(&ctx, &mut app, "AI 服务暂时不可用 · HTTP 500");
    type_text(&ctx, &mut app, "y");
    rest(&ctx, &mut app);
    assert_eq!(mock.count(), 1);
}

#[test]
fn a_request_changes_whole_lines_after_review() {
    let mock = Mock::start(|_| Answer::Json(200, text("# 问候\nprint('hi')")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "def f():\n    print('hi')\n");
    app.cfg.ai.editor_prediction = false;
    hit(&ctx, &mut app, Key::ArrowDown);
    press(&ctx, &mut app, Key::End, Modifiers::SHIFT);
    command(&ctx, &mut app, Key::K);
    type_text(&ctx, &mut app, "加注释");
    hit(&ctx, &mut app, Key::Enter);
    wait_label(&ctx, &mut app, "+     # 问候");
    // Nothing changes before it is applied, and Escape discards it.
    assert_eq!(state(&app).0, "def f():\n    print('hi')\n");
    hit(&ctx, &mut app, Key::Escape);
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(state(&app).0, "def f():\n    print('hi')\n");
    command(&ctx, &mut app, Key::K);
    click_label(&ctx, &mut app, "加注释");
    wait_label(&ctx, &mut app, "应用 ↵");
    hit(&ctx, &mut app, Key::Enter);
    let changed = "def f():\n    # 问候\n    print('hi')\n";
    assert_eq!(state(&app).0, changed);
    window_frame(&ctx, &mut app, vec![]);
    command(&ctx, &mut app, Key::Z);
    assert_eq!(state(&app).0, "def f():\n    print('hi')\n");
}

#[test]
fn code_is_written_below_a_line_with_text() {
    let mock = Mock::start(|_| Answer::Json(200, text("x = 1\n")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "# set x\ny = 2");
    command(&ctx, &mut app, Key::K);
    // Fast typing can put both in one frame.
    let events = vec![Event::Text("write it".into()), enter()];
    window_frame(&ctx, &mut app, events);
    wait_label(&ctx, &mut app, "+ x = 1");
    assert!(mock.requests.lock().unwrap()[0].body.contains("write it"));
    let mut release = enter();
    if let Event::Key { pressed, .. } = &mut release {
        *pressed = false;
    }
    window_frame(&ctx, &mut app, vec![release]);
    hit(&ctx, &mut app, Key::Enter);
    assert_eq!(state(&app).0, "# set x\nx = 1\ny = 2");
}

#[test]
fn a_selected_credential_is_never_sent() {
    let mock = Mock::start(|_| Answer::Json(200, text("x")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "a = 1\nPASSWORD = 'hunter2'\n");
    command(&ctx, &mut app, Key::A);
    command(&ctx, &mut app, Key::K);
    click_label(&ctx, &mut app, "修复问题");
    wait_label(&ctx, &mut app, "未发送：所选内容疑似含有密码或密钥 · L2");
    assert_eq!(mock.count(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn the_native_menu_passes_its_shortcut_to_the_editor() {
    let mock = Mock::start(|_| Answer::Json(200, text("x")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "a = 1");
    app.dispatch_menu(&ctx, Command::New);
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, "生成").is_none());
    app.dispatch_menu(&ctx, Command::Clear);
    wait_label(&ctx, &mut app, "生成");
}

#[test]
fn holding_escape_closes_only_the_request() {
    let mock = Mock::start(|_| Answer::Json(200, text("x")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "a = 1");
    command(&ctx, &mut app, Key::K);
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    // egui marks the later ones as repeated.
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![escape.clone()]);
    }
    type_text(&ctx, &mut app, "b");
    assert_eq!(state(&app).0, "ba = 1");
}

#[test]
fn a_request_can_delete_lines() {
    let mock = Mock::start(|_| Answer::Json(200, text("")));
    let (ctx, mut app) = open(&mock, "/srv/a.py", "a = 1\nb = 2\n");
    press(&ctx, &mut app, Key::ArrowDown, Modifiers::SHIFT);
    command(&ctx, &mut app, Key::K);
    type_text(&ctx, &mut app, "删除");
    hit(&ctx, &mut app, Key::Enter);
    wait_label(&ctx, &mut app, "- a = 1");
    hit(&ctx, &mut app, Key::Enter);
    assert_eq!(state(&app).0, "b = 2\n");
}

#[test]
fn applying_with_the_mouse_returns_to_the_editor() {
    let mock = Mock::start(|_| Answer::Json(200, text("app:\n  name: demo")));
    let (ctx, mut app) = open(&mock, "/srv/a.yaml", "");
    app.cfg.ai.editor_prediction = false;
    for button in ["修改要求", "放弃", "应用 ↵"] {
        command(&ctx, &mut app, Key::K);
        type_text(&ctx, &mut app, "写");
        hit(&ctx, &mut app, Key::Enter);
        wait_label(&ctx, &mut app, "应用 ↵");
        click_label(&ctx, &mut app, button);
        window_frame(&ctx, &mut app, vec![]);
        if button == "修改要求" {
            hit(&ctx, &mut app, Key::Escape);
        }
    }
    assert_eq!(state(&app).0, "app:\n  name: demo");
    type_text(&ctx, &mut app, "!");
    assert_eq!(state(&app).0, "app:\n  name: demo!");
}
