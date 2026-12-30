use super::*;
use crate::{connection::Launch, session::size};
use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};

mod assistant;
mod command_bar;
mod files;
mod input;
mod mcp;
mod preferences;
mod sender;
mod session_form;
mod shortcuts;
mod tabs;
mod terminal;
mod workspace;

fn desk(program: &str, args: &[&str], cwd: PathBuf) -> (Context, TerminalApp) {
    desk_in(program, args, cwd, crate::Language::SimplifiedChinese)
}

/// Exercise desktop controls without a PTY or a platform-specific shell.
fn desk_without_shell(language: crate::Language) -> (Context, TerminalApp) {
    let ctx = Context::default();
    let app = TerminalApp::start(
        &ctx,
        Settings {
            language,
            start_dir: "invalid".into(),
            ..Default::default()
        },
        None,
    );
    (ctx, app)
}

fn desk_in(
    program: &str,
    args: &[&str],
    cwd: PathBuf,
    language: crate::Language,
) -> (Context, TerminalApp) {
    let (ctx, mut app) = desk_without_shell(language);
    let launch = Launch {
        env: Vec::new(),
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
    // Screen readers and other tools turn this on. The platform adapter panics
    // if the focus is on something that is not in the window.
    ctx.enable_accesskit();
    let out = ctx.run(raw, |ctx| {
        app.update(ctx, &mut eframe::Frame::_new_kittest())
    });
    if let Some(update) = &out.platform_output.accesskit_update {
        let known = update.nodes.iter().any(|(id, _)| *id == update.focus);
        assert!(known, "the focused widget is not in the window");
    }
    out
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

fn open_main_with_cat(ctx: &Context, app: &mut TerminalApp, cwd: &std::path::Path) -> u64 {
    app.run(ctx, Command::New);
    let id = app.desk.active_id().unwrap();
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Local(Shell::Sh, cwd.into(), Default::default());
    pane.session = Session::spawn(
        Launch {
            env: Vec::new(),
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

fn click_label(ctx: &Context, app: &mut TerminalApp, label: &str) {
    for _ in 0..3 {
        window_frame(ctx, app, vec![]);
    }
    let out = window_frame(ctx, app, vec![]);
    let rect = label_rect(&out, label).unwrap_or_else(|| panic!("missing {label}"));
    window_click(ctx, app, rect.center());
}
