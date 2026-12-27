use super::*;
use crate::{connection::Launch, session::size};
use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

fn desk(program: &str, args: &[&str], cwd: PathBuf) -> (Context, TerminalApp) {
    let ctx = Context::default();
    // No login profile or user configuration is involved.
    let mut app = TerminalApp::start(
        &ctx,
        Settings {
            start_dir: "invalid".into(),
            ..Default::default()
        },
        None,
    );
    let launch = Launch {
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
