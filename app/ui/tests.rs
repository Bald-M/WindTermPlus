use super::*;
use crate::{connection::Launch, session::size};
use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

fn desk(program: &str, args: &[&str], cwd: PathBuf) -> (Context, TerminalApp) {
    desk_in(program, args, cwd, crate::Language::SimplifiedChinese)
}

fn desk_in(
    program: &str,
    args: &[&str],
    cwd: PathBuf,
    language: crate::Language,
) -> (Context, TerminalApp) {
    let ctx = Context::default();
    // No login profile or user configuration is involved.
    let mut app = TerminalApp::start(
        &ctx,
        Settings {
            language,
            start_dir: "invalid".into(),
            ..Default::default()
        },
        None,
    );
    let launch = Launch {
        profile: Default::default(),
        program: program.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        cwd,
    };
    let session = Session::spawn(launch, size(100, 24), &app.cfg, &ctx).unwrap();
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().session = Ok(session);
    (ctx, app)
}

fn send(ctx: &Context, app: &mut TerminalApp, events: Vec<Event>) {
    let mut raw = RawInput {
        events,
        ..Default::default()
    };
    app.keyboard(ctx, &mut raw);
}

fn enter() -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn wait_for_text(app: &TerminalApp, text: &str) {
    for _ in 0..400 {
        if app.active().unwrap().text().contains(text) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("did not see expected output: {text}");
}

fn modal_frame(ctx: &Context, app: &mut TerminalApp, events: Vec<Event>) -> egui::FullOutput {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(690., 440.));
    let raw = RawInput {
        screen_rect: Some(screen),
        events,
        ..Default::default()
    };
    ctx.run(raw, |ctx| app.dialogs(ctx, Palette::new(false)))
}

fn activate(ctx: &Context, app: &mut TerminalApp, label: &str) {
    for _ in 0..4 {
        let _ = modal_frame(ctx, app, vec![]);
    }
    let output = modal_frame(ctx, app, vec![]);
    let pos = output
        .shapes
        .into_iter()
        .find_map(|s| match s.shape {
            egui::Shape::Text(t)
                if t.galley.text() == label
                    && s.clip_rect.contains_rect(t.visual_bounding_rect()) =>
            {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("button not visible: {label}"));
    for pressed in [true, false] {
        let _ = modal_frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn ime_commits_once_and_preedit_keystrokes_do_not_reach_the_shell() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read -r text; echo GOT:$text"],
        std::env::temp_dir(),
    );
    send(
        &ctx,
        &mut app,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("ni".into())),
            enter(),
            Event::Ime(ImeEvent::Commit("你好".into())),
            Event::Ime(ImeEvent::Disabled),
            Event::Text("!".into()),
            enter(),
        ],
    );
    wait_for_text(&app, "GOT:你好!");
}

#[test]
fn copying_selection_outputs_text_and_paste_waits_for_confirmation() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "echo READY; read -r text; echo GOT:$text"],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "READY");
    app.active().unwrap().find("READY", false, false);
    send(&ctx, &mut app, vec![Event::Copy]);
    let output = ctx.run(Default::default(), |_| {});
    assert!(
        output
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,egui::OutputCommand::CopyText(s) if s=="READY"))
    );
    send(&ctx, &mut app, vec![Event::Paste("one\ntwo".into())]);
    assert!(matches!(app.dialog, Some(Dialog::Paste { .. })));
    assert!(!app.active().unwrap().text().contains("one"));
    activate(&ctx, &mut app, "确认粘贴");
    assert!(app.dialog.is_none());
    wait_for_text(&app, "GOT:one");
}

#[test]
fn modal_does_not_leak_field_input_to_the_terminal() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read -r text; echo GOT:$text"],
        std::env::temp_dir(),
    );
    app.run(&ctx, Command::Connect);
    send(
        &ctx,
        &mut app,
        vec![Event::Text("example.test".into()), enter()],
    );
    activate(&ctx, &mut app, "取消");
    send(&ctx, &mut app, vec![Event::Text("safe".into()), enter()]);
    wait_for_text(&app, "GOT:safe");
    assert!(!app.active().unwrap().text().contains("example.test"));
}

#[cfg(target_os = "macos")]
#[test]
fn sftp_drag_opens_the_transfer_form_and_needs_a_separate_enter() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("local file.txt");
    std::fs::write(&file, "sftp ui").unwrap();
    let (ctx, mut app) = desk(
        "/usr/bin/sftp",
        &["-F", "/dev/null", "-D", "/usr/libexec/sftp-server"],
        dir.path().into(),
    );
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(
        Protocol::Sftp,
        Server {
            host: "example.test".into(),
            ..Default::default()
        },
    );
    wait_for_text(&app, "sftp>");
    app.insert_paths(vec![file]);
    let Some(Dialog::Transfer { draft, .. }) = &mut app.dialog else {
        panic!("transfer form missing")
    };
    draft.remote = "uploaded.txt".into();
    activate(&ctx, &mut app, "插入上传命令");
    assert!(app.dialog.is_none());
    wait_for_text(&app, "uploaded.txt");
    let remote = dir.path().join("uploaded.txt");
    assert!(!remote.exists());
    send(&ctx, &mut app, vec![enter()]);
    for _ in 0..200 {
        if std::fs::read_to_string(&remote).as_deref().ok() == Some("sftp ui") {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("upload failed");
}

fn window_frame(ctx: &Context, app: &mut TerminalApp, events: Vec<Event>) -> egui::FullOutput {
    sized_frame(ctx, app, vec2(1160., 740.), events)
}

fn sized_frame(
    ctx: &Context,
    app: &mut TerminalApp,
    extent: egui::Vec2,
    events: Vec<Event>,
) -> egui::FullOutput {
    use eframe::App;
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, extent)),
        events,
        ..Default::default()
    };
    app.raw_input_hook(ctx, &mut raw);
    ctx.run(raw, |ctx| {
        app.update(ctx, &mut eframe::Frame::_new_kittest())
    })
}

fn click_and_type(pos: Pos2, events: Vec<Event>) -> Vec<Event> {
    let mut batch = vec![Event::PointerMoved(pos)];
    for pressed in [true, false] {
        batch.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    batch.extend(events);
    batch
}

fn right_click(ctx: &Context, app: &mut TerminalApp, pos: Pos2) {
    for _ in 0..2 {
        window_frame(ctx, app, vec![]);
    }
    let mut events = click_and_type(pos, vec![]);
    for e in &mut events {
        if let Event::PointerButton { button, .. } = e {
            *button = PointerButton::Secondary;
        }
    }
    window_frame(ctx, app, events);
}

fn window_click(ctx: &Context, app: &mut TerminalApp, pos: Pos2) {
    for pressed in [true, false] {
        window_frame(
            ctx,
            app,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

fn label_rect(output: &egui::FullOutput, label: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => {
            let rect = t.visual_bounding_rect().intersect(s.clip_rect);
            rect.is_positive().then_some(rect)
        }
        _ => None,
    })
}

#[test]
fn copy_on_selection_uses_the_final_word_line_or_dragged_range() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "printf 'Qwerty abc'; read -r v"],
        std::env::temp_dir(),
    );
    app.cfg.interface.local_copy = true;
    wait_for_text(&app, "Qwerty abc");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let output = window_frame(&ctx, &mut app, vec![]);
    let start = label_rect(&output, "Q").unwrap().center();
    let end = label_rect(&output, "y").unwrap().center();
    let clipboard = |frame: &egui::FullOutput| {
        frame.platform_output.commands.iter().find_map(|v| {
            if let egui::OutputCommand::CopyText(s) = v {
                Some(s.trim_end().to_owned())
            } else {
                None
            }
        })
    };
    for expected in [None, Some("Qwerty"), Some("Qwerty abc")] {
        let result = window_frame(&ctx, &mut app, click_and_type(start, vec![]));
        assert_eq!(clipboard(&result).as_deref(), expected);
    }
    let mut drag = click_and_type(start - vec2(2., 0.), vec![]);
    drag.pop();
    window_frame(&ctx, &mut app, drag);
    let finish = end + vec2(2., 0.);
    let result = window_frame(
        &ctx,
        &mut app,
        vec![
            Event::PointerMoved(finish),
            Event::PointerButton {
                pos: finish,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    assert_eq!(clipboard(&result).as_deref(), Some("Qwerty"));
}

#[test]
fn mixed_theme_answers_the_terminal_background_query_with_the_visible_color() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            r"stty raw -echo; printf '\033]11;?\007'; dd bs=1 count=24 2>/dev/null | tr -cd 'a-f0-9/:'; printf END",
        ],
        std::env::temp_dir(),
    );
    let mut cfg = app.cfg.clone();
    cfg.theme = crate::Theme::BlackAndWhite;
    app.save(&ctx, cfg).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while !app.active().unwrap().text().contains("END") && Instant::now() < until {
        window_frame(&ctx, &mut app, vec![]);
        std::thread::sleep(Duration::from_millis(2));
    }
    let text = app.active().unwrap().text();
    assert!(text.contains("2727/2828/2222"), "{text}");
}

#[test]
fn switching_language_translates_the_existing_launch_error_without_retrying() {
    let ctx = Context::default();
    let mut app = TerminalApp::start(
        &ctx,
        Settings {
            start_dir: "invalid".into(),
            ..Default::default()
        },
        None,
    );
    let id = app.desk.active_id().unwrap();
    let text_visible = |frame: &egui::FullOutput, prefix: &str| {
        frame
            .shapes
            .iter()
            .any(|i| matches!(&i.shape,egui::Shape::Text(t) if t.galley.text().starts_with(prefix)))
    };
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(text_visible(&output, "The start directory"));
    let mut next = app.cfg.clone();
    next.language = crate::Language::SimplifiedChinese;
    app.save(&ctx, next).unwrap();
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(text_visible(&output, "启动目录不存在"));
    assert_eq!(app.desk.active_id(), Some(id));
    assert!(app.desk.panes[&id].session.is_err());
}

#[test]
fn english_ui_switches_language_on_apply_without_restarting_the_shell() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::default(),
    );
    app.path = Some(temp.path().join("prefs.json"));
    // A disconnected drive in a previously saved profile must not prevent
    // changing the UI language, or cause a fallback directory to be saved.
    app.cfg.start_dir = temp.path().join("unmounted").to_string_lossy().into_owned();
    let id = app.desk.active_id();
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let initial = window_frame(&ctx, &mut app, vec![]);
    for name in [
        "Session",
        "Explorer",
        "Filer",
        "Outline",
        "No session opened",
        "Shell sessions",
        "Ready",
    ] {
        assert!(label_rect(&initial, name).is_some(), "{name}");
    }
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "Appearance");
    activate(&ctx, &mut app, "English");
    for _ in 0..2 {
        modal_frame(&ctx, &mut app, vec![]);
    }
    let choices = modal_frame(&ctx, &mut app, vec![]);
    let english = label_rect(&choices, "English").unwrap().center();
    let chinese = label_rect(&choices, "简体中文").unwrap().center();
    assert!((chinese.y - english.y - 20.).abs() < 3.);
    activate(&ctx, &mut app, "简体中文");
    activate(&ctx, &mut app, "Cancel");
    assert!(!app.path.as_ref().unwrap().exists());
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "Appearance");
    activate(&ctx, &mut app, "English");
    activate(&ctx, &mut app, "简体中文");
    activate(&ctx, &mut app, "Apply");
    let translated = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&translated, "资源管理器").is_some());
    assert!(label_rect(&translated, "Shell 会话").is_some());
    assert!(label_rect(&translated, "Explorer").is_none());
    assert_eq!(app.desk.active_id(), id);
    let saved = Settings::read(app.path.as_ref().unwrap()).unwrap();
    assert_eq!(
        saved.start_dir,
        temp.path().join("unmounted").to_string_lossy()
    );
    assert_eq!(
        serde_json::to_value(saved).unwrap()["language"],
        "SimplifiedChinese"
    );
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "外观");
    activate(&ctx, &mut app, "简体中文");
    activate(&ctx, &mut app, "English");
    activate(&ctx, &mut app, "应用设置");
    let restored = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&restored, "Explorer").is_some());
    assert_eq!(app.desk.active_id(), id);
}

#[test]
fn first_window_keeps_the_shell_below_an_empty_main_area() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    for (label, x, y) in [
        ("资源管理器", 50., 45.),
        ("文件管理器", 50., 262.),
        ("会话", 1005., 45.),
        ("历史命令", 1016., 262.),
        ("发送", 38., 479.),
        ("Shell", 118., 479.),
        ("就绪", 34., 726.),
    ] {
        assert!(frame.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.text()==label && t.visual_bounding_rect().center().distance(egui::pos2(x,y)) < 8.)),
            "{label} not in its dock");
    }
    assert!(label_rect(&frame, "没有打开会话").is_some());
    let shell = app.active().unwrap().size;
    assert_eq!((shell.num_lines, shell.num_cols), (9, 125));
}

#[test]
fn new_tabs_and_the_docked_shell_keep_separate_grids_and_input() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let dock = app.desk.active_id().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    let grid = app.active().unwrap().size;
    assert_eq!((grid.num_lines, grid.num_cols), (19, 77));
    send(&ctx, &mut app, vec![Event::Text("MAIN".into()), enter()]);
    wait_for_text(&app, "MAIN");
    window_click(&ctx, &mut app, egui::pos2(430., 600.));
    assert_eq!(app.desk.active_id(), Some(dock));
    send(&ctx, &mut app, vec![Event::Text("DOCK".into()), enter()]);
    wait_for_text(&app, "DOCK");
    assert!(!app.active().unwrap().text().contains("MAIN"));
    window_click(&ctx, &mut app, egui::pos2(430., 140.));
    assert_eq!(app.desk.active_id(), Some(main));
    assert!(!app.active().unwrap().text().contains("DOCK"));
}

#[test]
fn session_filter_accepts_text_without_typing_into_the_shell() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.servers = ["alpha", "beta"]
        .map(|host| Server {
            host: host.into(),
            ..Default::default()
        })
        .to_vec();
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(1050., 72.));
    window_frame(&ctx, &mut app, vec![Event::Text("beta".into())]);
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&output, "beta").is_some());
    assert!(label_rect(&output, "alpha").is_none());
    window_click(&ctx, &mut app, egui::pos2(420., 600.));
    send(&ctx, &mut app, vec![Event::Text("safe".into()), enter()]);
    wait_for_text(&app, "safe");
    assert!(!app.active().unwrap().text().contains("beta"));
}

#[test]
fn click_and_paste_in_one_frame_belong_to_the_new_editor() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(
        &ctx,
        &mut app,
        click_and_type(egui::pos2(1050., 72.), vec![Event::Paste("filter".into())]),
    );
    assert_eq!(app.docks.filters[docks::Panel::Sessions as usize], "filter");
    window_click(&ctx, &mut app, egui::pos2(420., 600.));
    window_frame(
        &ctx,
        &mut app,
        click_and_type(egui::pos2(542., 68.), vec![Event::Text("host".into())]),
    );
    assert_eq!(app.docks.address, "host");
    window_click(&ctx, &mut app, egui::pos2(420., 600.));
    send(&ctx, &mut app, vec![Event::Text("safe".into()), enter()]);
    wait_for_text(&app, "safe");
    let echo = app.active().unwrap().text();
    assert!(!echo.contains("host") && !echo.contains("filter"));
}

#[test]
fn terminal_input_before_during_and_after_a_click_stays_in_order() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let mut batch = click_and_type(
        egui::pos2(420., 600.),
        vec![Event::Text("after".into()), enter()],
    );
    batch.insert(2, Event::Text("during-".into()));
    batch.insert(0, Event::Text("before-".into()));
    window_frame(&ctx, &mut app, batch);
    wait_for_text(&app, "after");
    assert!(app.active().unwrap().text().contains("before-during-after"));
    let pos = egui::pos2(420., 600.);
    let mut batch = click_and_type(pos, vec![Event::Text("first-".into())]);
    batch.extend(click_and_type(
        pos,
        vec![Event::Text("second".into()), enter()],
    ));
    window_frame(&ctx, &mut app, batch);
    wait_for_text(&app, "second");
    assert!(app.active().unwrap().text().contains("first-second"));
}

#[test]
fn text_before_a_filter_click_never_moves_to_the_new_editor() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let mut batch = click_and_type(egui::pos2(1050., 72.), vec![Event::Paste("filter".into())]);
    batch.insert(0, Event::Text("prior".into()));
    window_frame(&ctx, &mut app, batch);
    assert_eq!(app.docks.filters[docks::Panel::Sessions as usize], "filter");
    wait_for_text(&app, "prior");
    assert!(!app.active().unwrap().text().contains("filter"));
}

#[test]
fn small_type_does_not_hide_the_terminal_at_the_toolbar_threshold() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.docks.layout.bottom = false;
    app.run(&ctx, Command::New);
    app.run(&ctx, Command::Split(Axis::Down));
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().session = Session::spawn(
        Launch {
            profile: Default::default(),
            program: "/bin/cat".into(),
            args: vec![],
            cwd: std::env::temp_dir(),
        },
        size(100, 24),
        &app.cfg,
        &ctx,
    );
    send(&ctx, &mut app, vec![Event::Text("Q".into())]);
    wait_for_text(&app, "Q");
    for (theme, chrome_height) in [
        (crate::settings::Theme::Dark, 84.),
        (crate::settings::Theme::Light, 94.),
    ] {
        theme::apply(&ctx, theme);
        for (size, row) in [(10., 14.), (11., 15.)] {
            app.cfg.font_size = size;
            let Node::Split { fraction, .. } = &mut app.desk.active_tab_mut().unwrap().root else {
                unreachable!()
            };
            *fraction = 1. - (chrome_height + row) / 650.;
            for _ in 0..2 {
                window_frame(&ctx, &mut app, vec![]);
            }
            let out = window_frame(&ctx, &mut app, vec![]);
            assert!(
                label_rect(&out, "Q").is_some(),
                "missing active pane at {size} pt in {theme:?}"
            );
        }
    }
}

#[test]
fn clicking_a_different_terminal_routes_batched_paste_and_ime_only_there() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    window_frame(
        &ctx,
        &mut app,
        click_and_type(
            egui::pos2(420., 600.),
            vec![
                Event::Paste("dock".into()),
                Event::Ime(ImeEvent::Commit("输入".into())),
                enter(),
            ],
        ),
    );
    assert_eq!(app.desk.active_id(), dock);
    wait_for_text(&app, "dock输入");
    app.run(&ctx, Command::Focus(main));
    send(&ctx, &mut app, vec![Event::Text("safe".into()), enter()]);
    wait_for_text(&app, "safe");
    let echo = app.active().unwrap().text();
    assert!(!echo.contains("dock") && !echo.contains("输入"));
}

#[test]
fn first_sender_frame_keeps_pasted_lines_for_review() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    window_click(&ctx, &mut app, egui::pos2(45., 479.));
    window_frame(&ctx, &mut app, vec![Event::Paste("one\ntwo".into())]);
    assert!(app.dialog.is_none());
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    assert!(
        matches!(&app.dialog, Some(Dialog::Paste { id, text, delivery:Some(_) }) if *id == main && text=="one\ntwo")
    );
    assert!(!app.active().unwrap().text().contains("one"));
}

#[test]
fn shallow_dock_keeps_the_active_terminal_visible_and_restores_nested_splits() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let small = vec2(650., 440.);
    for _ in 0..3 {
        sized_frame(&ctx, &mut app, small, vec![]);
    }
    send(&ctx, &mut app, vec![Event::Text("Q".into())]);
    wait_for_text(&app, "Q");
    for glyph in ["X", "Z"] {
        app.run(&ctx, Command::Split(Axis::Down));
        let id = app.desk.active_id().unwrap();
        app.desk.panes.get_mut(&id).unwrap().session = Session::spawn(
            Launch {
                profile: Default::default(),
                program: "/bin/cat".into(),
                args: vec![],
                cwd: dir.path().into(),
            },
            size(100, 24),
            &app.cfg,
            &ctx,
        );
        sized_frame(&ctx, &mut app, small, vec![Event::Text(glyph.into())]);
        wait_for_text(&app, glyph);
        let out = sized_frame(&ctx, &mut app, small, vec![]);
        assert!(
            label_rect(&out, glyph).is_some(),
            "active shell must be visible"
        );
    }
    app.run(&ctx, Command::NextPane);
    let out = sized_frame(&ctx, &mut app, small, vec![]);
    assert!(label_rect(&out, "Q").is_some());
    let out = sized_frame(&ctx, &mut app, vec2(1160., 1024.), vec![]);
    for glyph in ["Q", "X", "Z"] {
        assert!(
            label_rect(&out, glyph).is_some(),
            "missing restored pane {glyph}"
        );
    }
}

#[test]
fn empty_main_pane_menus_do_not_operate_on_the_dock() {
    for (pos, label) in [
        (egui::pos2(914., 43.), "左右分屏"),
        (egui::pos2(950., 70.), "查找…"),
    ] {
        let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
        let dock = app.desk.active_id();
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        window_click(&ctx, &mut app, pos);
        let out = window_frame(&ctx, &mut app, vec![]);
        let action = label_rect(&out, label).expect("local menu item");
        window_click(&ctx, &mut app, action.center());
        assert_eq!(app.desk.active_id(), dock);
        assert_eq!(app.desk.panes.len(), 1);
        assert!(app.find.is_none());
    }
}

#[test]
fn each_main_split_has_a_local_toolbar_and_close_target() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::New);
    let left = app.desk.active_id().unwrap();
    app.run(&ctx, Command::Split(Axis::Across));
    let right = app.desk.active_id().unwrap();
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let output = window_frame(&ctx, &mut app, vec![]);
    let a = label_rect(&output, "A").unwrap();
    let b = label_rect(&output, "B").expect("the second view needs its own group controls");
    assert!(a.center().x < 580. && b.center().x > 580.);
    window_click(&ctx, &mut app, egui::pos2(280., 46.));
    assert!(!app.desk.panes.contains_key(&left));
    assert_eq!(app.desk.active_id(), Some(right));
}

#[test]
fn address_bar_opens_a_reviewable_connection_without_writing_to_the_pty() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.servers.push(Server {
        name: "dev@example.test".into(),
        host: "invalid host".into(),
        ..Default::default()
    });
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let before = app.active().unwrap().text();
    window_click(&ctx, &mut app, egui::pos2(542., 68.));
    window_frame(&ctx, &mut app, vec![Event::Text("dev@example.test".into())]);
    window_frame(&ctx, &mut app, vec![enter()]);
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("missing server editor")
    };
    assert_eq!((&*draft.user, &*draft.host), ("dev", "example.test"));
    assert_eq!(app.desk.tabs.len(), 1);
    assert_eq!(app.active().unwrap().text(), before);
}

#[test]
fn closing_the_last_main_tab_leaves_the_docked_shell_accessible() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let shell = app.desk.active_id().unwrap();
    app.run(&ctx, Command::New);
    app.run(&ctx, Command::ClosePane);
    assert_eq!(app.desk.active_id(), Some(shell));
    app.run(&ctx, Command::ToggleBottom);
    send(&ctx, &mut app, vec![Event::Text("hidden".into()), enter()]);
    app.run(&ctx, Command::ToggleBottom);
    send(&ctx, &mut app, vec![Event::Text("visible".into()), enter()]);
    wait_for_text(&app, "visible");
    assert!(!app.active().unwrap().text().contains("hidden"));
}

#[test]
fn status_tracks_logical_lines_across_wraps_scrollback_and_resize() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    send(
        &ctx,
        &mut app,
        vec![Event::Text(format!("{}END", "W".repeat(335)))],
    );
    wait_for_text(&app, "END");
    for extent in [vec2(1160., 740.), vec2(690., 455.), vec2(1160., 740.)] {
        sized_frame(&ctx, &mut app, extent, vec![]);
        let out = sized_frame(&ctx, &mut app, extent, vec![]);
        let col = app
            .active()
            .unwrap()
            .grid
            .lock()
            .grid()
            .cursor
            .point
            .column
            .0;
        assert!(
            label_rect(&out, &format!("行 1  字符 {col}")).is_some(),
            "wrapped line at {extent:?}"
        );
        let end = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "W" => {
                    Some(t.visual_bounding_rect().right())
                }
                _ => None,
            })
            .fold(0_f32, f32::max);
        assert!(label_rect(&out, "↴").unwrap().left() >= end);
    }
}

#[test]
#[cfg(target_os = "macos")]
fn command_history_and_terminal_cover_the_same_prompt_symbols() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    window_frame(&ctx, &mut app, vec![]);
    for font in [
        egui::FontId::proportional(12.),
        egui::FontId::monospace(13.),
    ] {
        assert!(
            ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, "✓ 中文输入")),
            "{font:?}"
        );
    }
}

#[test]
fn connection_form_matches_the_reference_tree_and_requires_a_destination() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let title = label_rect(&out, "新建会话").unwrap();
    let connect = out
        .shapes
        .iter()
        .find_map(|item| match &item.shape {
            egui::Shape::Text(t)
                if t.galley.text() == "连接" && t.visual_bounding_rect().center().x > 750. =>
            {
                Some(t.visual_bounding_rect())
            }
            _ => None,
        })
        .expect("connect action");
    assert!((title.center().x - 580.).abs() < 2.);
    assert!((connect.center().y - title.center().y - 600.).abs() < 10.);
    for name in [
        "终端",
        "键盘",
        "窗口",
        "选择",
        "公钥",
        "SFTP",
        "分组:(G)",
        "描述:(D)",
    ] {
        assert!(label_rect(&out, name).is_some(), "{name}");
    }
    window_click(&ctx, &mut app, connect.center());
    assert!(matches!(&app.dialog, Some(Dialog::Server { error, .. }) if error.is_empty()));
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn resizing_and_visiting_defaults_keep_the_connection_draft() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let before = window_frame(&ctx, &mut app, vec![Event::Text("host.test".into())]);
    let initial = label_rect(&before, "新建会话").unwrap().center();
    window_click(&ctx, &mut app, egui::pos2(314., initial.y));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let enlarged = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&enlarged, "新建会话").unwrap().center().y < initial.y - 20.);
    let defaults = label_rect(&enlarged, "编辑默认设置…").unwrap().center();
    window_click(&ctx, &mut app, defaults);
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Server {
            mode: SessionEdit::Defaults { parent: Some(_) },
            ..
        })
    ));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "终端:(T)").is_some());
    assert!(label_rect(&page, "主机:(H)").is_none());
    activate(&ctx, &mut app, "取消");
    assert!(matches!(&app.dialog, Some(Dialog::Server { draft, .. }) if draft.host=="host.test"));
    activate(&ctx, &mut app, "编辑默认设置…");
    click_label(&ctx, &mut app, "验证");
    click_label(&ctx, &mut app, "尝试密码认证");
    activate(&ctx, &mut app, "取消");
    assert!(
        matches!(&app.dialog, Some(Dialog::Server { draft, .. }) if draft.host=="host.test" && draft.options.password)
    );
    activate(&ctx, &mut app, "取消");
    assert!(app.dialog.is_none());
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn default_session_sheet_saves_only_reusable_options_and_preserves_the_draft() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    let path = temp.path().join("settings.json");
    app.path = Some(path.clone());
    app.cfg.servers.push(Server {
        host: "old.test".into(),
        ..Default::default()
    });
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("alice@pending.test".into())],
    );
    click_label(&ctx, &mut app, "Edit Default Settings...");
    click_label(&ctx, &mut app, "Authentication");
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "Edit Default Settings...").is_none());
    assert!(label_rect(&page, "New Session").is_none());
    click_label(&ctx, &mut app, "Attempt password authentication");
    click_label(&ctx, &mut app, "Save");
    assert!(
        matches!(&app.dialog,Some(Dialog::Server{draft,..}) if draft.host=="pending.test" && draft.user=="alice" && draft.options.password)
    );
    click_label(&ctx, &mut app, "Cancel");
    let json = std::fs::read_to_string(&path).unwrap();
    assert!(!json.contains("pending.test") && !json.contains("alice"));
    app.cfg = Settings::read(&path).unwrap();
    assert_eq!(app.cfg.servers.len(), 1);
    assert!(app.cfg.servers[0].options.password);
    app.run(&ctx, Command::Connect);
    assert!(
        matches!(&app.dialog,Some(Dialog::Server{draft,..}) if !draft.options.password && draft.host.is_empty())
    );
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn sysmon_switch_in_shell_defaults_does_not_change_ssh_settings() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    app.path = Some(temp.path().join("settings.json"));
    app.run(&ctx, Command::EditDefaults);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(330., 64.));
    let frame = window_frame(&ctx, &mut app, vec![]);
    let row = label_rect(&frame, "Sysmon:").unwrap();
    window_click(&ctx, &mut app, egui::pos2(598., row.center().y));
    click_label(&ctx, &mut app, "Save");
    let cfg = Settings::read(app.path.as_ref().unwrap()).unwrap();
    assert_ne!(
        cfg.session_defaults.local,
        crate::TerminalOptions::default()
    );
    assert_eq!(
        cfg.session_defaults.ssh.terminal,
        crate::TerminalOptions::default()
    );
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn a_long_description_stays_inside_its_own_scroll_area() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.run(&ctx, Command::Connect);
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!()
    };
    draft.description = "many lines\n".repeat(24);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let description = frame
        .shapes
        .iter()
        .find(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text().contains("many lines")))
        .expect("description");
    let switch = label_rect(&frame, "Sftp:").expect("file transfer switch");
    assert!(
        description.clip_rect.bottom() < switch.top(),
        "{:?}",
        description.clip_rect
    );
    assert!(description.clip_rect.height() <= 96.);
}

#[test]
fn saved_session_context_menu_opens_the_property_sheet() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.cfg.servers.push(Server {
        host: "node.test".into(),
        name: "Example".into(),
        ..Default::default()
    });
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let pos = label_rect(&frame, "Example").unwrap().center();
    right_click(&ctx, &mut app, pos);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let menu = window_frame(&ctx, &mut app, vec![]);
    for name in [
        "Open",
        "Duplicate",
        "Move To...",
        "Remove",
        "New Session",
        "Import",
        "Property",
        "Alt+Return",
    ] {
        assert!(label_rect(&menu, name).is_some(), "{name}");
    }
    window_click(
        &ctx,
        &mut app,
        label_rect(&menu, "Property").unwrap().center(),
    );
    assert!(matches!(
        app.dialog,
        Some(Dialog::Server {
            mode: SessionEdit::Saved(0),
            ..
        })
    ));
    assert_eq!(app.desk.panes.len(), 1);
    click_label(&ctx, &mut app, "Cancel");
    right_click(&ctx, &mut app, pos);
    click_label(&ctx, &mut app, "Duplicate");
    assert!(
        matches!(&app.dialog,Some(Dialog::Server {mode:SessionEdit::New,draft,..}) if draft.name=="Example (Copy)" && draft.host=="node.test")
    );
    assert_eq!(app.cfg.servers.len(), 1);
    click_label(&ctx, &mut app, "Save");
    assert_eq!(app.cfg.servers.len(), 2);
    assert_eq!(app.desk.panes.len(), 1);
    right_click(&ctx, &mut app, pos);
    click_label(&ctx, &mut app, "Move To...");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("Test group".into())]);
    click_label(&ctx, &mut app, "Save");
    assert_eq!(app.cfg.servers[0].group, "Test group");
    assert!(app.cfg.servers[1].group.is_empty());
}

#[test]
fn saved_menu_arrow_and_keyboard_focus_do_not_open_the_default_connection() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    // Invalid even if a regression dispatches Open. No network is needed.
    app.cfg.servers.push(Server {
        host: "invalid host".into(),
        name: "Example".into(),
        ..Default::default()
    });
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let at = label_rect(&frame, "Example").unwrap().center();
    right_click(&ctx, &mut app, at);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let target = label_rect(&frame, "Property").unwrap().center();
    // Tab through the actual focus order instead of depending on auto-generated IDs.
    for _ in 0..80 {
        let focused = ctx
            .memory(|m| m.focused())
            .and_then(|id| ctx.read_response(id));
        if focused.is_some_and(|r| r.rect.height() == 28. && r.rect.contains(target)) {
            break;
        }
        let mut tab = enter();
        if let Event::Key { key, .. } = &mut tab {
            *key = Key::Tab;
        }
        window_frame(&ctx, &mut app, vec![tab]);
        window_frame(&ctx, &mut app, vec![]);
    }
    assert!(
        ctx.memory(|m| m.focused())
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|r| r.rect.height() == 28. && r.rect.contains(target))
    );
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(matches!(
        app.dialog,
        Some(Dialog::Server {
            mode: SessionEdit::Saved(0),
            ..
        })
    ));
    click_label(&ctx, &mut app, "Cancel");
    right_click(&ctx, &mut app, at);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let open = label_rect(&frame, "Open").unwrap();
    window_click(&ctx, &mut app, open.left_center() + vec2(139., 0.));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let sub = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&sub, "Open SSH").is_some() && label_rect(&sub, "Open SFTP").is_some());
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn connection_overrides_can_return_to_the_system_configuration() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    let mut server = Server {
        host: "node.test".into(),
        ..Default::default()
    };
    server.options.tcp_keepalive = Some(false);
    server.options.keepalive = Some(30);
    server.options.timeout = Some(15);
    app.cfg.servers.push(server);
    app.run(&ctx, Command::Edit(0));
    click_label(&ctx, &mut app, "Connection");
    let out = window_frame(&ctx, &mut app, vec![]);
    for text in [
        "Enable TCP keepalives (SO_KEEPALIVE option)",
        "30 seconds",
        "15 seconds",
    ] {
        let at = label_rect(&out, text)
            .unwrap_or_else(|| panic!("missing {text}"))
            .center();
        right_click(&ctx, &mut app, at);
    }
    click_label(&ctx, &mut app, "Save");
    assert_eq!(
        app.cfg.servers[0].args(Protocol::Ssh).unwrap(),
        ["--", "node.test"]
    );
}

#[test]
fn session_icon_palette_commits_only_the_chosen_session_on_save() {
    let tmp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in("/bin/cat", &[], tmp.path().into(), crate::Language::English);
    let path = tmp.path().join("settings.json");
    app.path = Some(path.clone());
    app.cfg.servers.push(Server {
        host: "example.test".into(),
        ..Default::default()
    });
    let old = app.cfg.servers[0].clone();
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(Protocol::Ssh, old.clone());
    for save in [false, true] {
        app.run(&ctx, Command::Edit(0));
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        window_click(&ctx, &mut app, egui::pos2(875., 195.));
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        // Blue star, fourth row and fourth column.
        window_click(&ctx, &mut app, egui::pos2(829., 323.));
        assert!(matches!(&app.dialog, Some(Dialog::Server{draft,..}) if *draft != old));
        assert_eq!(app.cfg.servers[0], old);
        click_label(&ctx, &mut app, if save { "Save" } else { "Cancel" });
        assert_eq!(path.exists(), save);
    }
    let stored = Settings::read(&path).unwrap();
    assert_eq!(stored.servers, app.cfg.servers);
    assert_eq!(
        app.desk.panes[&id].target,
        Target::Remote(Protocol::Ssh, stored.servers[0].clone())
    );
    assert!(app.desk.panes[&id].live());
    assert_eq!(
        serde_json::to_value(&stored).unwrap()["servers"][0]["options"]["terminal"]["icon"],
        33
    );
    assert!(stored.session_defaults == Box::default());
    assert_eq!(
        stored.servers[0].args(Protocol::Ssh),
        old.args(Protocol::Ssh)
    );
}

#[test]
fn saved_session_group_and_description_are_visible_and_filterable() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.servers = serde_json::from_str(r#"[{"host":"host.example.test","name":"示例节点","group":"开发环境","description":"测试服务器"}]"#).unwrap();
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let group = label_rect(&out, "开发环境").expect("saved folder").center();
    assert!(label_rect(&out, "示例节点").is_some());
    window_click(&ctx, &mut app, group);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "示例节点").is_none());
    app.docks.filters[docks::Panel::Sessions as usize] = "测试服务器".into();
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "示例节点").is_some());
}

#[test]
fn switching_ssh_to_sftp_saves_only_on_explicit_request() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        modal_frame(&ctx, &mut app, vec![]);
    }
    modal_frame(&ctx, &mut app, vec![Event::Text("node.test".into())]);
    for label in ["SFTP", "仅打开 SFTP 会话"] {
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        let out = window_frame(&ctx, &mut app, vec![]);
        let pos = label_rect(&out, label).expect(label).center();
        window_click(&ctx, &mut app, pos);
    }
    assert!(app.cfg.servers.is_empty());
    activate(&ctx, &mut app, "保存");
    assert_eq!(app.cfg.servers[0].protocol, Protocol::Sftp);
    assert_eq!(app.cfg.servers[0].host, "node.test");
    assert_eq!(app.desk.panes.len(), 1);
}

#[test]
fn session_group_picker_offers_existing_groups_without_changing_saved_sessions() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.cfg.servers.push(Server {
        host: "existing.test".into(),
        group: "Test>Hosts".into(),
        ..Default::default()
    });
    app.docks.filters[docks::Panel::Sessions as usize] = "hide the saved group".into();
    app.run(&ctx, Command::Connect);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(882., 253.));
    click_label(&ctx, &mut app, "Test>Hosts");
    assert!(
        matches!(&app.dialog, Some(Dialog::Server { draft, .. }) if draft.group == "Test>Hosts")
    );
    click_label(&ctx, &mut app, "Cancel");
    assert_eq!(app.cfg.servers.len(), 1);
}

#[test]
fn session_editor_can_switch_between_local_and_remote_without_losing_the_host() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        modal_frame(&ctx, &mut app, vec![]);
    }
    modal_frame(&ctx, &mut app, vec![Event::Text("node.test".into())]);
    activate(&ctx, &mut app, "Shell");
    let local = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&local, "分组:(G)").is_some());
    activate(&ctx, &mut app, "进程");
    let process = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&process, "工作目录:").is_some());
    activate(&ctx, &mut app, "SSH");
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("missing draft")
    };
    assert_eq!(draft.host, "node.test");
}

#[test]
fn preferences_select_a_page_without_changing_live_settings_before_apply() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let before = app.cfg.clone();
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "外观");
    let closed = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&closed, "dige-black").is_some());
    assert!(label_rect(&closed, "dige-white").is_none());
    assert!(label_rect(&closed, "窗口不透明度:(W)").is_some());
    activate(&ctx, &mut app, "dige-black");
    activate(&ctx, &mut app, "dige-white");
    assert!(matches!(
        &app.dialog,
        Some(Dialog::Preferences { draft, .. }) if draft.theme == crate::settings::Theme::Light
    ));
    assert_eq!(app.cfg, before);
    activate(&ctx, &mut app, "取消");
    assert_eq!(app.cfg, before);
    assert!(app.dialog.is_none());
}

#[test]
fn preferences_navigation_matches_the_mac_window_and_preserves_group_state() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Settings);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    for (label, x, y) in [
        ("外观", 325., 117.),
        ("命令历史", 345., 285.),
        ("插入符", 345., 381.),
        ("字体", 345., 405.),
        ("快捷栏", 345., 525.),
    ] {
        let rect = label_rect(&out, label).expect(label);
        assert!(
            (rect.left() - x).abs() < 4. && (rect.center().y - y).abs() < 4.,
            "{label} at {rect:?}"
        );
    }
    window_click(&ctx, &mut app, egui::pos2(312., 333.));
    let collapsed = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&collapsed, "插入符").is_none());
    assert!(label_rect(&collapsed, "快捷栏").is_some());
    window_click(&ctx, &mut app, egui::pos2(312., 333.));
    window_click(&ctx, &mut app, egui::pos2(360., 381.));
    let cursor = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&cursor, "闪烁").is_some());
    assert!(label_rect(&cursor, "关闭").is_some());
}

#[test]
fn original_mixed_theme_is_available_and_persists_from_the_appearance_page() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    let path = temp.path().join("settings.json");
    app.path = Some(path.clone());
    app.cfg.start_dir = temp.path().to_string_lossy().into_owned();
    app.run(&ctx, Command::Settings);
    for label in ["Appearance", "dige-black", "dige-black-and-white", "Apply"] {
        activate(&ctx, &mut app, label);
    }
    assert!(!ctx.style().visuals.dark_mode);
    let stored = Settings::read(&path).unwrap();
    assert_eq!(serde_json::to_value(stored.theme).unwrap(), "BlackAndWhite");
    assert_eq!(app.cfg, stored);
}

#[test]
fn applying_the_theme_from_a_small_preferences_window_saves_the_selected_value() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let (ctx, mut app) = desk("/bin/cat", &[], temp.path().into());
    app.path = Some(path.clone());
    app.cfg.start_dir = temp.path().to_string_lossy().into_owned();
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "外观");
    activate(&ctx, &mut app, "dige-black");
    activate(&ctx, &mut app, "dige-white");
    assert!(!path.exists());
    activate(&ctx, &mut app, "应用设置");
    assert!(app.dialog.is_none());
    assert_eq!(app.cfg.theme, crate::settings::Theme::Light);
    assert_eq!(Settings::read(&path).unwrap(), app.cfg);
}

#[test]
fn restoring_the_default_start_directory_clears_the_preferences_error() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.start_dir.clear();
    app.run(&ctx, Command::Settings);
    activate(&ctx, &mut app, "本地终端…");
    activate(&ctx, &mut app, "主目录  ~");
    modal_frame(&ctx, &mut app, vec![Event::Text("x".into())]);
    activate(&ctx, &mut app, "应用设置");
    let warning = "请选择存在的目录或使用绝对路径";
    let bad = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&bad, warning).is_some());
    activate(&ctx, &mut app, "x");
    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    modal_frame(&ctx, &mut app, vec![press(Key::End), press(Key::Backspace)]);
    let restored = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&restored, "关闭").is_some());
    assert!(label_rect(&restored, warning).is_none());
    assert!(app.cfg.start_dir.is_empty());
}

fn open_main_with_cat(ctx: &Context, app: &mut TerminalApp, cwd: &std::path::Path) -> u64 {
    app.run(ctx, Command::New);
    let id = app.desk.active_id().unwrap();
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Local(Shell::Sh, cwd.into(), Default::default());
    pane.session = Session::spawn(
        Launch {
            profile: Default::default(),
            program: "/bin/cat".into(),
            args: vec![],
            cwd: cwd.into(),
        },
        size(100, 24),
        &app.cfg,
        ctx,
    );
    for _ in 0..3 {
        window_frame(ctx, app, vec![]);
    }
    id
}

#[test]
fn session_toolbar_disconnect_preserves_the_tab_and_its_scrollback() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let id = open_main_with_cat(&ctx, &mut app, dir.path());
    send(&ctx, &mut app, vec![Event::Text("before".into()), enter()]);
    wait_for_text(&app, "before");
    window_click(&ctx, &mut app, egui::pos2(282., 75.));
    assert_eq!(
        app.desk.tabs.len(),
        2,
        "reconnect must not duplicate a live session"
    );
    window_click(&ctx, &mut app, egui::pos2(256., 75.));
    activate(&ctx, &mut app, "取消");
    assert!(app.desk.panes[&id].live());
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(256., 75.));
    activate(&ctx, &mut app, "断开");
    assert_eq!(app.desk.active_id(), Some(id));
    assert!(!app.desk.panes[&id].live());
    assert!(app.active().unwrap().text().contains("before"));
    assert!(app.desk.panes[&dock].live());
}

#[test]
fn disabled_sftp_hides_transfer_actions_and_cannot_create_a_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    let mut server = Server {
        host: "example.test".into(),
        ..Default::default()
    };
    app.desk.panes.get_mut(&main).unwrap().target = Target::Remote(Protocol::Ssh, server.clone());
    let enabled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&enabled, "打开 SFTP").is_some());
    server.options.sftp = false;
    app.cfg.servers.push(server.clone());
    app.desk.panes.get_mut(&main).unwrap().target = Target::Remote(Protocol::Ssh, server);
    let disabled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&disabled, "打开 SFTP").is_none());
    let n = app.desk.tabs.len();
    app.run(&ctx, Command::Sftp);
    app.run(&ctx, Command::Saved(0, Protocol::Sftp));
    assert_eq!(app.desk.tabs.len(), n);
    assert_eq!(app.desk.active_id(), Some(main));
}

#[test]
fn file_manager_transfers_follow_the_main_session_even_when_dock_has_focus() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.desk.panes.get_mut(&main).unwrap().target =
        Target::Remote(Protocol::Sftp, Server::default());
    app.run(&ctx, Command::Focus(dock));
    let out = window_frame(&ctx, &mut app, vec![]);
    let pos = label_rect(&out, "上传文件…").unwrap().center();
    window_click(&ctx, &mut app, pos);
    assert!(matches!(app.dialog, Some(Dialog::Transfer { id, .. }) if id == main));
}

#[test]
fn session_preferences_submenu_opens_both_settings_sheets() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    for desired in ["Settings...", "Default Session Settings..."] {
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        window_click(&ctx, &mut app, egui::pos2(22., 15.));
        let menu = window_frame(&ctx, &mut app, vec![]);
        let row = label_rect(&menu, "Preferences")
            .expect("Preferences submenu")
            .center();
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![Event::PointerMoved(row)]);
        }
        let popup = window_frame(&ctx, &mut app, vec![]);
        let item = label_rect(&popup, desired)
            .expect("settings menu item")
            .center();
        window_click(&ctx, &mut app, item);
        if desired == "Settings..." {
            assert!(matches!(app.dialog, Some(Dialog::Preferences { .. })));
        } else {
            assert!(matches!(
                app.dialog,
                Some(Dialog::Server {
                    mode: SessionEdit::Defaults { parent: None },
                    ..
                })
            ));
        }
        app.dialog = None;
    }
}

#[test]
fn menu_actions_and_layout_controls_work_with_the_terminal_in_focus() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(22., 15.));
    let out = window_frame(&ctx, &mut app, vec![]);
    let pos = label_rect(&out, "新建会话…").expect("menu item").center();
    window_click(&ctx, &mut app, pos);
    assert!(matches!(app.dialog, Some(Dialog::Server { .. })));
    activate(&ctx, &mut app, "取消");
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(183., 45.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "资源管理器").is_none());
    assert!(label_rect(&out, "文件管理器").unwrap().center().y < 50.);
}

#[test]
fn whole_word_search_counts_matches_without_matching_inside_words() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "echo 'cat Cat CAT bobcat cats'; read -r text"],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "cats");
    app.run(&ctx, Command::Find);
    app.find.as_mut().unwrap().word = true;
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![Event::Text("CAT".into())]);
    window_click(&ctx, &mut app, egui::pos2(1093., 662.));
    assert_eq!(app.find.as_ref().unwrap().count, Some(3));
    window_click(&ctx, &mut app, egui::pos2(834., 662.));
    window_click(&ctx, &mut app, egui::pos2(1093., 662.));
    assert_eq!(app.find.as_ref().unwrap().count, Some(1));
}

#[test]
fn sender_multiline_insert_requires_review_for_the_active_main_pane() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    window_click(&ctx, &mut app, egui::pos2(45., 479.));
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(55., 531.));
    window_frame(&ctx, &mut app, vec![Event::Paste("one\ntwo".into())]);
    assert!(app.dialog.is_none());
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    assert!(
        matches!(&app.dialog, Some(Dialog::Paste { id, text, .. }) if *id == main && text == "one\ntwo")
    );
    assert!(!app.active().unwrap().text().contains("one"));
}

#[test]
#[cfg(target_os = "macos")]
fn shell_tree_shows_the_installed_macos_shells_and_opens_on_double_click() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(1030., 101.));
    let out = window_frame(&ctx, &mut app, vec![]);
    for name in ["bash", "csh", "dash", "ksh", "sh"] {
        if std::path::Path::new("/bin").join(name).is_file() {
            assert!(label_rect(&out, name).is_some(), "{name}");
        }
    }
    let pos = label_rect(&out, "sh").unwrap().center();
    window_click(&ctx, &mut app, pos);
    assert_eq!(app.desk.focused, Group::Shell);
    window_click(&ctx, &mut app, pos);
    assert_eq!(app.desk.focused, Group::Main);
    assert!(matches!(
        app.desk.active().unwrap().target,
        Target::Local(Shell::Sh, ..)
    ));
}

#[test]
fn leaving_the_sender_cancels_pending_lines_instead_of_redirecting_them() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::ShowSender);
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(56., 533.));
    window_frame(&ctx, &mut app, vec![Event::Paste("first\nsecond\n".into())]);
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    activate(&ctx, &mut app, "确认粘贴");
    window_frame(&ctx, &mut app, vec![]);
    wait_for_text(&app, "first");
    assert!(!app.active().unwrap().text().contains("second"));
    app.run(&ctx, Command::Focus(dock));
    window_frame(&ctx, &mut app, vec![]);
    assert!(!app.sender.running());
    assert!(!app.active().unwrap().text().contains("second"));
    app.run(&ctx, Command::Focus(main));
    assert!(!app.active().unwrap().text().contains("second"));
}

#[test]
fn focus_mode_offers_layout_controls_and_restores_a_hidden_sidebar_on_exit() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let dock = app.desk.active_id();
    app.run(&ctx, Command::ToggleRight);
    app.run(&ctx, Command::FocusMode);
    for _ in 0..3 {
        modal_frame(&ctx, &mut app, vec![]);
    }
    let out = modal_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "全屏").is_some());
    assert!(label_rect(&out, "菜单栏").is_some());
    activate(&ctx, &mut app, "取消");
    assert_eq!(app.desk.active_id(), dock);
    app.run(&ctx, Command::FocusMode);
    activate(&ctx, &mut app, "OK");
    assert!(app.dialog.is_none());
    app.run(&ctx, Command::ToggleRight);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "历史命令").is_some());
    app.run(&ctx, Command::FocusMode);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "历史命令").is_none());
    assert_eq!(app.desk.active_id(), dock);
}

#[test]
fn collapsed_command_output_keeps_the_grid_and_pointer_selection_intact() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'test $ ls\\r\\nfile.txt\\r\\ntest $ echo done\\r\\ndone\\r\\ntest $ '; read -r text",
        ],
        dir.path().into(),
    );
    wait_for_text(&app, "file.txt");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(
        output
            .shapes
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Text(t)
        if t.galley.text() == "l" && t.override_text_color == Some(theme::hex(0x66d9ef)))),
        "default command echo should be highlighted"
    );
    let original = app.active().unwrap().text();
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "…").is_some(), "collapsed block indicator");
    let start = egui::pos2(138., 563.);
    let end = egui::pos2(167., 563.);
    for (pos, pressed) in [(start, true), (end, true), (end, false)] {
        let mut events = vec![Event::PointerMoved(pos)];
        if pos == start || !pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        window_frame(&ctx, &mut app, events);
    }
    assert_eq!(app.active().unwrap().copy().as_deref(), Some("done"));
    assert_eq!(app.active().unwrap().text(), original);
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "…").is_none());
}

#[test]
fn search_reveals_a_matching_line_inside_a_folded_block() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'test $ ls\\nfile.txt\\ntest $ '; read -r text",
        ],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "file.txt");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "…").is_some());
    app.run(&ctx, Command::Find);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![Event::Text("file.txt".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "…").is_none());
    assert_eq!(app.active().unwrap().copy().as_deref(), Some("file.txt"));
}

#[test]
fn dragging_the_side_separator_resizes_the_live_grid() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    let from = egui::pos2(193.5, 190.);
    let to = egui::pos2(273.5, 190.);
    for (pos, pressed) in [(from, Some(true)), (to, None), (to, Some(false))] {
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        window_frame(&ctx, &mut app, events);
    }
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.active().unwrap().size.num_cols, 67);
}

#[test]
fn expanded_sender_never_sends_unreviewed_keypresses_to_an_invisible_main_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::ShowSender);
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(1112., 480.));
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.docks.layout.expanded);
    send(
        &ctx,
        &mut app,
        vec![Event::Text("unreviewed".into()), enter()],
    );
    app.run(&ctx, Command::New);
    app.run(&ctx, Command::ClosePane);
    send(&ctx, &mut app, vec![Event::Text("visible".into()), enter()]);
    wait_for_text(&app, "visible");
    assert!(!app.active().unwrap().text().contains("unreviewed"));
}

#[test]
fn clearing_the_filer_path_only_edits_the_field_until_enter() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("untouched"), "content").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(86., 289.));
    window_frame(&ctx, &mut app, vec![Event::Text("draft".into())]);
    let edited = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&edited, "draft").is_some());
    assert!(label_rect(&edited, "untouched").is_some());
    assert!(!app.active().unwrap().text().contains("draft"));
    window_click(&ctx, &mut app, egui::pos2(510., 200.));
    let cancelled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&cancelled, "draft").is_none());
    assert!(label_rect(&cancelled, "untouched").is_some());
}

#[test]
fn hidden_files_stay_visible_after_closing_and_reopening_the_main_shell() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(".hidden"), "test").unwrap();
    std::fs::write(dir.path().join("visible"), "test").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let mut next = app.cfg.clone();
    next.interface.hidden_files = true;
    app.save(&ctx, next).unwrap();
    for _ in 0..2 {
        let main = open_main_with_cat(&ctx, &mut app, dir.path());
        let until = Instant::now() + Duration::from_secs(5);
        let mut frame = window_frame(&ctx, &mut app, vec![]);
        while label_rect(&frame, "visible").is_none() && Instant::now() < until {
            frame = window_frame(&ctx, &mut app, vec![]);
        }
        assert!(label_rect(&frame, ".hidden").is_some());
        app.close(main, true);
        assert!(app.desk.current(Group::Main).is_none());
        window_frame(&ctx, &mut app, vec![]);
    }
}

#[test]
fn file_manager_sorts_on_the_header_and_inserts_a_quoted_path_in_the_main_pane() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("alpha"), "first").unwrap();
    std::fs::write(dir.path().join("zeta name"), "last").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::Focus(dock));
    let mut frame = window_frame(&ctx, &mut app, vec![]);
    let deadline = Instant::now() + Duration::from_secs(4);
    while label_rect(&frame, "alpha").is_none() && Instant::now() < deadline {
        std::thread::yield_now();
        frame = window_frame(&ctx, &mut app, vec![]);
    }
    let before = label_rect(&frame, "alpha").expect("file entries");
    assert!(before.top() < label_rect(&frame, "zeta name").unwrap().top());
    let header = label_rect(&frame, "名称").unwrap();
    window_click(&ctx, &mut app, header.center());
    let sorted = window_frame(&ctx, &mut app, vec![]);
    let file = label_rect(&sorted, "zeta name").expect("wide filename column");
    assert!(file.top() < label_rect(&sorted, "alpha").unwrap().top());
    for _ in 0..2 {
        window_click(&ctx, &mut app, file.center());
    }
    assert_eq!(app.desk.active_id(), Some(main));
    wait_for_text(&app, "zeta name'");
    assert!(
        !app.desk.panes[&dock]
            .session
            .as_ref()
            .unwrap()
            .text()
            .contains("zeta")
    );
}

#[test]
fn native_title_follows_the_main_tab_while_the_bottom_shell_takes_focus() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    open_main_with_cat(&ctx, &mut app, dir.path());
    app.desk.active_tab_mut().unwrap().custom_title = "本地测试".into();
    app.run(&ctx, Command::Focus(dock));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(out.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|cmd|
        matches!(cmd, ViewportCommand::Title(title) if title == "本地测试 - WindTermPlus")));
}

fn click_label(ctx: &Context, app: &mut TerminalApp, label: &str) {
    for _ in 0..3 {
        window_frame(ctx, app, vec![]);
    }
    let out = window_frame(ctx, app, vec![]);
    let rect = label_rect(&out, label).unwrap_or_else(|| panic!("missing {label}"));
    window_click(ctx, app, rect.center());
}

#[test]
fn authentication_editor_has_the_reference_controls_and_commits_only_on_save() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    app.path = Some(temp.path().join("settings.json"));
    app.cfg.servers.push(Server {
        host: "server.test".into(),
        ..Default::default()
    });
    let id = app.desk.active_id();
    for commit in [false, true] {
        app.run(&ctx, Command::Edit(0));
        click_label(&ctx, &mut app, "Authentication");
        let frame = window_frame(&ctx, &mut app, vec![]);
        for label in [
            "Connection",
            "Proxy",
            "Agent",
            "Ciphers",
            "Key Exchange",
            "MAC Hashes",
            "Public Keys",
            "SFTP",
            "X11",
            "Automatic authentication methods:",
            "Attempt password authentication",
            "Attempt public-key authentication",
            "Attempt keyboard-interactive authentication",
            "Attempt gssapi-with-mic authentication",
            "When session is authenticating:",
            "Verifying the server's fingerprint",
            "macOS",
            "Linux",
            "Windows",
            "Identity file for authentication:",
            "Execute command after authentication:",
            "Saved automatic authentication:",
            "View",
            "Clear",
            "Edit Default Settings...",
            "Cancel",
            "Save",
        ] {
            assert!(label_rect(&frame, label).is_some(), "{label}");
        }
        assert!(label_rect(&frame, "Session Settings").is_none());
        let nav = label_rect(&frame, "Authentication").unwrap();
        let heading = label_rect(&frame, "Automatic authentication methods:").unwrap();
        assert!((heading.left() - nav.left() - 175.).abs() < 2.);
        assert!((nav.center().y - heading.center().y - 284.).abs() < 2.);
        click_label(&ctx, &mut app, "Attempt password authentication");
        click_label(&ctx, &mut app, "Linux");
        click_label(&ctx, &mut app, "macOS");
        click_label(&ctx, &mut app, if commit { "Save" } else { "Cancel" });
        assert!(app.dialog.is_none());
        assert_eq!(app.desk.active_id(), id);
        let argv = app.cfg.servers[0].args(Protocol::Ssh).unwrap();
        assert_eq!(
            argv.iter().any(|a| a == "PasswordAuthentication=no"),
            commit
        );
        assert_eq!(app.path.as_ref().unwrap().exists(), commit);
    }
    assert_eq!(
        Settings::read(app.path.as_ref().unwrap()).unwrap().servers,
        app.cfg.servers
    );
}

#[test]
fn every_ssh_page_is_reachable_and_navigation_preserves_the_unsaved_host() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("demo@node.test".into())]);
    for (i, caption) in [
        "Host:",
        "Answer back:",
        "Bell styles:",
        "Initial modes:",
        "Backspace sends:",
        "When the remote wants to read the clipboard:",
        "Log types:",
        "Columns:",
        "Word Separators:",
        "SSH",
        "TCP connection options:",
        "Proxy Type:",
        "Automatic authentication methods:",
        "Identity agent for authentication:",
        "Ciphers order:",
        "Key exchange order:",
        "MAC hashes order:",
        "Public keys order:",
        "Automatically fix invalid path characters",
        "X11 display:",
        "Specify the protocol when dragging and dropping files:",
    ]
    .into_iter()
    .enumerate()
    {
        window_click(&ctx, &mut app, egui::pos2(342., 126. + i as f32 * 24.));
        let frame = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&frame, caption).is_some(), "page {i}: {caption}");
        if i == 8 {
            assert!(label_rect(&frame, r#"`!@#$^*()=[{]}|;:'",<>?"#).is_some());
        }
    }
    window_click(&ctx, &mut app, egui::pos2(342., 126.));
    click_label(&ctx, &mut app, "Save");
    assert_eq!(app.cfg.servers.len(), 1);
    assert_eq!(app.cfg.servers[0].host, "node.test");
    assert_eq!(app.cfg.servers[0].user, "demo");
}

#[test]
fn preferences_pages_are_navigable_and_appearance_changes_are_transactional() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    app.path = Some(temp.path().join("options.json"));
    app.cfg.start_dir = temp.path().to_string_lossy().into_owned();
    let base = app.cfg.clone();
    app.run(&ctx, Command::Settings);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    for (n, caption) in [
        "Startup",
        "English",
        "Proxy Type",
        "Search Engines",
        "Lock Screen",
        "Tab Features",
        "Paste Dialog",
        "Completion",
        "Capacity",
        "Tracking Events",
        "Spacing",
        "Binary base:",
        "Shape:",
        "Default Font",
        "Highlight the caret line",
        "Wrap mode:",
        "Widgets",
        "Show hidden items",
        "Show group title",
    ]
    .into_iter()
    .enumerate()
    {
        window_click(&ctx, &mut app, egui::pos2(369., 93. + n as f32 * 24.));
        let page = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&page, caption).is_some(), "{n}: {caption}");
    }
    window_click(&ctx, &mut app, egui::pos2(373., 429.));
    click_label(&ctx, &mut app, "Highlight the caret line");
    assert_eq!(app.cfg, base);
    click_label(&ctx, &mut app, "Cancel");
    assert_eq!(app.cfg, base);
    app.run(&ctx, Command::Settings);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(373., 429.));
    click_label(&ctx, &mut app, "Highlight the caret line");
    click_label(&ctx, &mut app, "Apply");
    assert!(app.dialog.is_none());
    assert_ne!(app.cfg, base);
    assert_eq!(Settings::read(app.path.as_ref().unwrap()).unwrap(), app.cfg);
}

#[test]
fn application_page_offers_four_local_startup_slots_without_opening_remote_sessions() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.run(&ctx, Command::Settings);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let page = window_frame(&ctx, &mut app, vec![]);
    for name in [
        "Session 1:",
        "Session 2:",
        "Session 3:",
        "Session 4:",
        "Local Shell...",
    ] {
        assert!(label_rect(&page, name).is_some(), "{name}");
    }
    click_label(&ctx, &mut app, "A specific session or set of sessions");
    let enabled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&enabled, "Default shell").is_some());
    click_label(&ctx, &mut app, "Local Shell...");
    let defaults = window_frame(&ctx, &mut app, vec![]);
    for name in ["Shell:", "Directory:", "Back"] {
        assert!(label_rect(&defaults, name).is_some(), "{name}");
    }
    click_label(&ctx, &mut app, "Back");
    click_label(&ctx, &mut app, "Cancel");
    assert!(app.dialog.is_none());
    assert_eq!(app.desk.tabs.len(), 1);
}

#[test]
fn unsupported_protocol_pages_show_their_settings_without_modifying_ssh() {
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        std::env::temp_dir(),
        crate::Language::English,
    );
    app.run(&ctx, Command::Connect);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("test.example".into())]);
    for (x, row, caption) in [
        (580., 10, "TCP connection options:"),
        (707., 3, "Initial modes:"),
        (839., 10, "Baud Rate:"),
    ] {
        window_click(&ctx, &mut app, egui::pos2(x, 92.));
        window_click(&ctx, &mut app, egui::pos2(378., 126. + row as f32 * 24.));
        let out = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&out, caption).is_some(), "{caption}");
        window_click(&ctx, &mut app, egui::pos2(506., 154.));
    }
    window_click(&ctx, &mut app, egui::pos2(452., 92.));
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("missing draft")
    };
    assert_eq!(draft.host, "test.example");
    assert_eq!(*draft.options, crate::SessionOptions::default());
}
