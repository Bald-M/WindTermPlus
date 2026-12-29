use super::*;
use crate::ui::shortcuts::Chord;

fn clipboard_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD
    } else {
        Modifiers::CTRL | Modifiers::SHIFT
    }
}

fn released(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        modifiers,
        pressed: false,
        repeat: false,
        physical_key: Some(key),
    }
}

#[test]
fn releasing_a_paste_shortcut_in_one_frame_does_not_bypass_unbinding() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.shortcuts.insert("paste".into(), String::new());
    let fast_paste = || {
        vec![
            Event::Paste("hidden\n".into()),
            released(Key::V, clipboard_modifiers()),
        ]
    };
    send(&ctx, &mut app, fast_paste());
    assert!(app.dialog.is_none());
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "新建本地终端");
    window_frame(&ctx, &mut app, fast_paste());
    let out = window_frame(&ctx, &mut app, vec![]);
    let chord = Chord::event(Key::V, clipboard_modifiers()).label();
    assert!(
        out.shapes
            .iter()
            .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains(&chord)))
    );
}

#[test]
fn a_custom_paste_request_survives_the_intermediate_empty_frame_once() {
    use eframe::App;
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let modifiers = clipboard_modifiers();
    app.cfg
        .shortcuts
        .insert("paste".into(), Chord::event(Key::P, modifiers).name());
    let frame = |app: &mut TerminalApp, events| {
        let mut raw = RawInput {
            events,
            modifiers,
            ..Default::default()
        };
        app.raw_input_hook(&ctx, &mut raw);
        let _ = ctx.run(raw, |_| {});
    };
    frame(&mut app, vec![press(Key::P, modifiers)]);
    frame(&mut app, vec![]);
    frame(&mut app, vec![Event::Paste("requested\n".into())]);
    assert!(matches!(&app.dialog, Some(Dialog::Paste {text, ..}) if text == "requested\n"));
    app.dialog = None;
    frame(&mut app, vec![Event::Paste("disabled\n".into())]);
    assert!(app.dialog.is_none());
    frame(&mut app, vec![press(Key::P, modifiers)]);
    for _ in 0..5 {
        frame(&mut app, vec![]);
    }
    frame(&mut app, vec![Event::Paste("expired\n".into())]);
    assert!(app.dialog.is_none());
}

#[test]
fn focus_shortcuts_keep_batched_input_away_from_the_previous_shell() {
    for action in ["focus_address", "focus_sessions", "toggle_sender"] {
        let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
        let id = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
        let before = app.desk.panes[&id].session.as_ref().unwrap().inputs.get();
        app.cfg.shortcuts.insert(action.into(), "F8".into());
        let out = window_frame(
            &ctx,
            &mut app,
            vec![press(Key::F8, Modifiers::NONE), Event::Text("draft".into())],
        );
        assert_eq!(
            app.desk.panes[&id].session.as_ref().unwrap().inputs.get(),
            before,
            "{action}"
        );
        assert!(
            label_rect(&out, "draft").is_some()
                || label_rect(&window_frame(&ctx, &mut app, vec![]), "draft").is_some(),
            "{action}"
        );
    }
}

#[test]
fn a_window_close_during_recording_preserves_the_preferences_draft() {
    use eframe::App;
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "New Local Shell");
    window_frame(&ctx, &mut app, vec![press(Key::F8, Modifiers::ALT)]);
    click_label(&ctx, &mut app, "New Session");
    let mut raw = RawInput::default();
    raw.viewports
        .get_mut(&raw.viewport_id)
        .unwrap()
        .events
        .push(egui::ViewportEvent::Close);
    raw.events.push(press(Key::F4, Modifiers::ALT));
    app.raw_input_hook(&ctx, &mut raw);
    let _ = ctx.run(raw, |ctx| {
        app.update(ctx, &mut eframe::Frame::_new_kittest())
    });
    assert!(!app.quitting);
    assert!(
        matches!(&app.dialog, Some(Dialog::Preferences{draft, ..}) if draft.shortcuts["new"] == "Alt+F8")
    );
}

#[test]
fn keyboard_help_has_its_own_platform_chord() {
    let cfg = Settings::default();
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let help = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD
    } else {
        ctrl_shift | Modifiers::ALT
    };
    assert_eq!(cfg.shortcut(Key::Slash, help), Some(Command::Help));
    assert_eq!(
        cfg.shortcut(Key::Slash, ctrl_shift),
        Some(Command::SelectPromptInput(None))
    );
    if !cfg!(target_os = "macos") {
        assert_eq!(cfg.shortcut(Key::F4, Modifiers::ALT), None);
        assert!(!Chord::event(Key::F4, Modifiers::ALT).available());
    }
}

#[test]
fn edit_shortcuts_cannot_be_reassigned_to_window_actions() {
    let mods = clipboard_modifiers();
    let z = Chord::event(Key::Z, mods);
    let mut cfg = Settings::default();
    cfg.shortcuts.insert("close_pane".into(), z.name());
    assert!(cfg.validate_shortcuts(cfg.language).is_err());
    assert_eq!(cfg.shortcut(z.key, z.mods), None);
}

#[cfg(target_os = "macos")]
#[test]
fn fullscreen_uses_the_native_equivalent_as_its_default() {
    let mut cfg = Settings::default();
    let mods = Modifiers::CTRL | Modifiers::MAC_CMD;
    assert_eq!(cfg.shortcut(Key::F, mods), Some(Command::Fullscreen));
    cfg.shortcuts.insert("fullscreen".into(), "F8".into());
    assert_eq!(cfg.shortcut(Key::F, mods), None);
    assert_eq!(
        cfg.shortcut(Key::F8, Modifiers::NONE),
        Some(Command::Fullscreen)
    );
}

#[test]
fn bad_settings_stay_protected_without_reenabling_writes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let history = temp.path().join("command-history.json");
    std::fs::write(&path, "malformed").unwrap();
    std::fs::write(&history, "keep").unwrap();
    let ctx = Context::default();
    let app = TerminalApp::load_settings(&ctx, Some(path.clone()), crate::Language::English);
    assert!(app.path.is_none());
    assert!(matches!(app.dialog, Some(Dialog::Error(_))));
    for file in [&path, &history] {
        assert!(
            app.cfg
                .export_shortcuts(file, app.protected_settings())
                .is_err()
        );
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "malformed");
    assert_eq!(std::fs::read_to_string(&history).unwrap(), "keep");
}

#[test]
fn focus_shortcut_and_enter_never_submit_a_draft_to_the_shell() {
    for action in ["focus_address", "focus_sessions", "toggle_sender"] {
        let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
        let id = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
        let before = app.desk.panes[&id].session.as_ref().unwrap().inputs.get();
        app.cfg.shortcuts.insert(action.into(), "F8".into());
        window_frame(
            &ctx,
            &mut app,
            vec![
                press(Key::F8, Modifiers::NONE),
                Event::Text("test.invalid".into()),
                enter(),
            ],
        );
        assert_eq!(
            app.desk.panes[&id].session.as_ref().unwrap().inputs.get(),
            before,
            "{action}"
        );
        if action == "focus_address" {
            assert!(
                matches!(&app.dialog, Some(Dialog::Server{draft, ..}) if draft.host=="test.invalid")
            );
        }
    }
}

#[test]
fn arrow_bindings_leave_word_motion_in_focused_text_fields() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.shortcuts.insert("new".into(), "Alt+Left".into());
    app.run(&ctx, Command::FocusCommandBar);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let count = app.desk.panes.len();
    let mut raw = RawInput {
        events: vec![press(Key::ArrowLeft, Modifiers::ALT)],
        ..Default::default()
    };
    app.keyboard(&ctx, &mut raw);
    assert_eq!(raw.events, [press(Key::ArrowLeft, Modifiers::ALT)]);
    assert_eq!(app.desk.panes.len(), count);
}
