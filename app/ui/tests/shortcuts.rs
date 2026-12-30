use super::*;

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        modifiers,
        physical_key: None,
        repeat: false,
        pressed: true,
    }
}

#[test]
fn custom_shortcuts_replace_defaults_and_can_be_disabled_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("settings.json");
    std::fs::write(
        &file,
        r#"{"start_dir":"invalid","shortcuts":{"toggle_bottom":"Alt+F8","toggle_sidebar":""}}"#,
    )
    .unwrap();
    let ctx = Context::default();
    let mut app = TerminalApp::start(&ctx, Settings::read(&file).unwrap(), Some(file));
    let before = app.docks.layout;
    send(&ctx, &mut app, vec![press(Key::F8, Modifiers::ALT)]);
    assert_ne!(app.docks.layout.bottom, before.bottom);
    send(
        &ctx,
        &mut app,
        vec![
            press(Key::B, Modifiers::MAC_CMD | Modifiers::SHIFT),
            press(Key::B, Modifiers::MAC_CMD),
        ],
    );
    assert_ne!(app.docks.layout.bottom, before.bottom);
    assert_eq!(app.docks.layout.visible, before.visible);
}

#[test]
fn help_opens_the_editable_shortcuts_page() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Help);
    assert!(matches!(app.dialog, Some(Dialog::Preferences { .. })));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    for label in [
        "Keyboard Shortcuts",
        "New Local Shell",
        "Import",
        "Export",
        "Reset All",
    ] {
        assert!(label_rect(&frame, label).is_some(), "{label}");
    }
}

#[test]
fn recording_keeps_a_draft_rejects_conflicts_and_updates_the_running_window() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let file = dir.path().join("settings.json");
    app.path = Some(file.clone());
    app.run(&ctx, Command::Help);
    let original = if cfg!(target_os = "macos") {
        "⌘T"
    } else {
        "Ctrl+Shift+T"
    };
    click_label(&ctx, &mut app, original);
    assert!(
        matches!(&app.dialog, Some(Dialog::Preferences { keyboard, .. }) if keyboard.recording())
    );
    window_frame(&ctx, &mut app, vec![press(Key::N, Modifiers::MAC_CMD)]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(out.shapes.iter().any(
        |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("already assigned"))
    ));
    window_frame(&ctx, &mut app, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(matches!(app.dialog, Some(Dialog::Preferences { .. })));
    click_label(&ctx, &mut app, original);
    assert!(
        matches!(&app.dialog, Some(Dialog::Preferences { keyboard, .. }) if keyboard.recording())
    );
    window_frame(&ctx, &mut app, vec![press(Key::F8, Modifiers::ALT)]);
    assert!(!file.exists());
    click_label(&ctx, &mut app, "Cancel");
    assert!(!file.exists());
    assert!(app.dialog.is_none());
    app.run(&ctx, Command::Settings);
    click_label(&ctx, &mut app, "Keyboard Shortcuts");
    click_label(&ctx, &mut app, original);
    assert!(
        matches!(&app.dialog, Some(Dialog::Preferences { keyboard, .. }) if keyboard.recording())
    );
    window_frame(&ctx, &mut app, vec![press(Key::F8, Modifiers::ALT)]);
    click_label(&ctx, &mut app, "Apply");
    assert!(app.dialog.is_none());
    assert_eq!(Settings::read(&file).unwrap().shortcuts["new"], "Alt+F8");
    let count = app.desk.panes.len();
    send(&ctx, &mut app, vec![press(Key::T, Modifiers::MAC_CMD)]);
    assert_eq!(app.desk.panes.len(), count);
    send(&ctx, &mut app, vec![press(Key::F8, Modifiers::ALT)]);
    assert_eq!(app.desk.panes.len(), count + 1);
}

#[test]
fn shortcut_files_round_trip_only_bindings_and_reject_partial_or_ambiguous_data() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("keys.json");
    let mut cfg = Settings::default();
    cfg.shortcuts.insert("new".into(), "Alt+F8".into());
    cfg.shortcuts.insert("find".into(), String::new());
    cfg.ai.open_key = "Alt+F9".into();
    cfg.ai.previous_key.clear();
    cfg.start_dir = "private-folder".into();
    cfg.ai.base_url = "https://private.test".into();
    cfg.export_shortcuts(&file, None).unwrap();
    let json = std::fs::read_to_string(&file).unwrap();
    assert!(!json.contains("private"));
    let mut other = Settings::default();
    other.shortcuts.insert("connect".into(), "Alt+F7".into());
    other.import_shortcuts(&file).unwrap();
    assert_eq!(other.shortcuts, cfg.shortcuts);
    assert_eq!(other.ai.open_key, "Alt+F9");
    assert!(other.ai.previous_key.is_empty());
    assert_ne!(other.start_dir, cfg.start_dir);
    let before = other.clone();
    for bad in [
        "{}",
        "not JSON",
        &json.replace("Alt+F8", "Ctrl+C"),
        &json.replace("Alt+F8", "Alt+F9"),
        &json.replace("Alt+F8", "Cmd++"),
        &json.replace("\"new\"", "\"unknown\""),
    ] {
        std::fs::write(&file, bad).unwrap();
        assert!(other.import_shortcuts(&file).is_err(), "{bad}");
        assert_eq!(other, before);
    }
}

#[test]
fn only_menus_with_shortcut_hints_show_the_updated_binding() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let mut next = app.cfg.clone();
    next.shortcuts
        .insert("split_across".into(), "Alt+F8".into());
    next.shortcuts.insert("split_down".into(), String::new());
    app.save(&ctx, next).unwrap();
    open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    let hotkey = if cfg!(target_os = "macos") {
        "⌥F8"
    } else {
        "Alt+F8"
    };
    click_label(&ctx, &mut app, "Window");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "Split View Horizontally").is_some());
    assert!(label_rect(&out, hotkey).is_none());
    window_frame(&ctx, &mut app, vec![press(Key::Escape, Modifiers::NONE)]);
    click_label(&ctx, &mut app, "A");
    let group = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&group, hotkey).is_some());
    for old in [
        "Meta+D",
        "Meta+Shift+D",
        "⌘D",
        "⇧⌘D",
        "Ctrl+Shift+D",
        "Ctrl+Shift+Alt+D",
    ] {
        assert!(label_rect(&group, old).is_none());
    }
}

#[test]
fn clipboard_events_honor_unbinding_without_disabling_explicit_paste() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    for name in ["copy", "paste", "paste_selection"] {
        app.cfg.shortcuts.insert(name.into(), String::new());
    }
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD
    } else {
        Modifiers::CTRL | Modifiers::SHIFT
    };
    let mut raw = RawInput {
        events: vec![Event::Paste("stale\n".into())],
        modifiers,
        ..Default::default()
    };
    app.keyboard(&ctx, &mut raw);
    assert!(app.dialog.is_none());
    send(&ctx, &mut app, vec![Event::Paste("explicit\n".into())]);
    assert!(matches!(&app.dialog, Some(Dialog::Paste {text, ..}) if text == "explicit\n"));
}

#[test]
fn an_alt_binding_never_types_its_companion_text_into_the_shell() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read text; echo GOT:$text"],
        std::env::temp_dir(),
    );
    app.cfg
        .shortcuts
        .insert("toggle_sidebar".into(), "Alt+U".into());
    send(
        &ctx,
        &mut app,
        vec![
            press(Key::U, Modifiers::ALT),
            Event::Text("u".into()),
            Event::Text("after".into()),
            enter(),
        ],
    );
    wait_for_text(&app, "GOT:");
    assert!(app.active().unwrap().text().contains("GOT:after"));
}

#[cfg(target_os = "macos")]
#[test]
fn recording_never_dispatches_a_queued_native_quit() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "⌘T");
    let mut raw = RawInput {
        events: vec![press(Key::Q, Modifiers::MAC_CMD)],
        ..Default::default()
    };
    app.keyboard_with_menu(&ctx, &mut raw, &[Command::Quit]);
    assert!(!app.quitting);
    assert!(matches!(app.dialog, Some(Dialog::Preferences { .. })));
}

#[test]
fn another_window_cannot_create_a_duplicate_binding_during_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let before = Settings::default();
    before.save(&path).unwrap();
    let mut first = before.clone();
    first.shortcuts.insert("new".into(), "Alt+F9".into());
    first.save_changes(&path, &before).unwrap();
    let mut second = before.clone();
    second.ai.open_key = "Alt+F9".into();
    assert!(second.save_changes(&path, &before).is_err());
    assert_eq!(Settings::read(&path).unwrap(), first);
    second.ai.open_key = "Alt+F10".into();
    let saved = second.save_changes(&path, &before).unwrap();
    assert_eq!(saved.shortcuts["new"], "Alt+F9");
    assert_eq!(saved.ai.open_key, "Alt+F10");
    assert_eq!(Settings::read(&path).unwrap(), saved);
}

#[test]
fn search_by_key_unbind_and_restore_do_not_touch_other_preferences() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.ai.next_key = "Alt+F6".into();
    app.cfg.ai.model = "keep-this-model".into();
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "Search actions or keys");
    window_frame(&ctx, &mut app, vec![Event::Text("Alt+F6".into())]);
    let filtered = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&filtered, "New Local Shell").is_none());
    assert!(label_rect(&filtered, "Next Prediction").is_some());
    click_label(&ctx, &mut app, "Next Prediction");
    window_frame(&ctx, &mut app, vec![press(Key::Backspace, Modifiers::NONE)]);
    click_label(&ctx, &mut app, "Apply");
    assert!(app.cfg.ai.next_key.is_empty());
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "Reset All");
    click_label(&ctx, &mut app, "Apply");
    assert_eq!(app.cfg.ai.next_key, "Alt+Down");
    assert_eq!(app.cfg.ai.model, "keep-this-model");
}

#[test]
fn default_and_custom_chords_round_trip_and_never_duplicate_an_action_id() {
    use crate::ui::shortcuts::{ALL, Chord};
    let defaults = Settings::default();
    let mut ids = std::collections::HashSet::new();
    for &b in ALL {
        assert!(ids.insert(b.id), "{}", b.id);
        if let Some(c) = b.default {
            assert_eq!(Chord::parse(&c.name()), Some(c), "{}", b.id);
            assert_eq!(
                defaults.shortcut(c.key, c.mods),
                Some(b.command),
                "{}",
                b.id
            );
        }
    }
    for &k in Key::ALL {
        let c = Chord::event(k, Modifiers::ALT);
        if c.available() {
            assert_eq!(Chord::parse(&c.name()), Some(c), "{k:?}");
        }
    }
}

#[test]
fn compact_shortcuts_reveal_the_selected_page_and_keep_the_footer_visible() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Help);
    let small = vec2(650., 440.);
    for _ in 0..8 {
        sized_frame(&ctx, &mut app, small, vec![]);
    }
    let frame = sized_frame(&ctx, &mut app, small, vec![]);
    for label in [
        "Keyboard Shortcuts",
        "New Local Shell",
        "Import",
        "Reset All",
        "Close",
    ] {
        assert!(label_rect(&frame, label).is_some(), "{label}");
    }
}

#[test]
fn searching_a_chord_accepts_text_modifier_names_in_any_order() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg
        .shortcuts
        .insert("new".into(), "Alt+Shift+F8".into());
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "Search actions or keys");
    window_frame(&ctx, &mut app, vec![Event::Text("shift+alt+f8".into())]);
    let filtered = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&filtered, "New Local Shell").is_some());
    assert!(label_rect(&filtered, "New Session").is_none());
}

#[test]
fn a_single_reset_only_changes_the_selected_action() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.shortcuts.insert("new".into(), "Alt+F8".into());
    app.cfg.shortcuts.insert("connect".into(), "Alt+F9".into());
    app.run(&ctx, Command::Help);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let reset = label_rect(&frame, egui_phosphor::regular::ARROW_COUNTER_CLOCKWISE).unwrap();
    window_click(&ctx, &mut app, reset.center());
    click_label(&ctx, &mut app, "Apply");
    assert!(!app.cfg.shortcuts.contains_key("new"));
    assert_eq!(app.cfg.shortcuts["connect"], "Alt+F9");
}

#[test]
fn alt_shortcuts_do_not_type_into_a_new_command_editor_or_an_existing_draft() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let first = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    let second = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    app.cfg
        .shortcuts
        .insert("edit_command".into(), "Alt+U".into());
    app.cfg.shortcuts.insert("next_tab".into(), "Alt+J".into());
    app.run(&ctx, Command::Find);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(
        &ctx,
        &mut app,
        vec![
            press(Key::U, Modifiers::ALT),
            Event::Text("u".into()),
            Event::Text("from-search".into()),
        ],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "from-search").is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![press(Key::J, Modifiers::ALT), Event::Text("j".into())],
    );
    assert_eq!(app.desk.active_id(), Some(first));
    window_frame(
        &ctx,
        &mut app,
        vec![press(Key::J, Modifiers::ALT), Event::Text("j".into())],
    );
    assert_eq!(app.desk.active_id(), Some(second));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "from-search").is_some());
}

#[test]
fn additional_menu_commands_can_be_assigned_without_displacing_existing_defaults() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let old = app.cfg.interface.show_wrap;
    app.cfg
        .shortcuts
        .insert("toggle_wrap_symbols".into(), "Alt+F6".into());
    send(&ctx, &mut app, vec![press(Key::F6, Modifiers::ALT)]);
    assert_ne!(old, app.cfg.interface.show_wrap);
}

#[test]
fn changing_a_prediction_shortcut_does_not_require_a_valid_service_address() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.ai.base_url = "incomplete".into();
    app.cfg.ai.next_key = "Alt+F6".into();
    app.run(&ctx, Command::Help);
    click_label(&ctx, &mut app, "Reset All");
    click_label(&ctx, &mut app, "Apply");
    assert!(app.dialog.is_none());
    assert_eq!(app.cfg.ai.base_url, "incomplete");
    assert_eq!(app.cfg.ai.next_key, "Alt+Down");
}

#[test]
fn assistant_preferences_link_to_the_same_filtered_editor() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Settings);
    click_label(&ctx, &mut app, "AI Assistant");
    for _ in 0..8 {
        window_frame(
            &ctx,
            &mut app,
            vec![
                Event::PointerMoved(egui::pos2(605., 359.)),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0., -160.),
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    click_label(&ctx, &mut app, "Manage Shortcuts");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "Next Prediction").is_some());
    assert!(label_rect(&out, "New Local Shell").is_none());
    click_label(&ctx, &mut app, "Next Prediction");
    window_frame(&ctx, &mut app, vec![press(Key::F6, Modifiers::ALT)]);
    click_label(&ctx, &mut app, "Apply");
    assert_eq!(app.cfg.ai.next_key, "Alt+F6");
}

#[test]
fn import_rejects_duplicate_records_unsupported_versions_and_oversized_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shortcuts.json");
    let mut cfg = Settings::default();
    cfg.shortcuts.insert("new".into(), "Alt+F9".into());
    let original = cfg.clone();
    for input in [
        r#"{"version":1,"bindings":[["new","Alt+F8"],["new","Alt+F9"]]}"#.to_owned(),
        r#"{"version":2,"bindings":[]}"#.to_owned(),
        r#"{"version":1,"bindings":[],"other":"unrelated"}"#.to_owned(),
        format!(r#"{{"version":1,"bindings":[]}}{}"#, " ".repeat(65536)),
    ] {
        std::fs::write(&path, input).unwrap();
        assert!(cfg.import_shortcuts(&path).is_err());
        assert_eq!(original, cfg);
    }
    assert!(
        cfg.import_shortcuts(&dir.path().join("missing.json"))
            .is_err()
    );
    assert!(cfg.export_shortcuts(dir.path(), None).is_err());
}

#[cfg(target_os = "macos")]
#[test]
fn the_terminal_cut_equivalent_can_be_disabled_separately() {
    let mut cfg = Settings::default();
    assert_eq!(
        cfg.shortcut(Key::X, Modifiers::MAC_CMD),
        Some(Command::Copy)
    );
    cfg.shortcuts.insert("copy_cut".into(), String::new());
    assert_eq!(cfg.shortcut(Key::X, Modifiers::MAC_CMD), None);
    assert_eq!(
        cfg.shortcut(Key::C, Modifiers::MAC_CMD),
        Some(Command::Copy)
    );
}

#[test]
fn a_printable_key_or_a_terminal_control_sequence_cannot_be_bound() {
    use crate::ui::shortcuts::{ALL, Chord};
    let cfg = Settings::default();
    let new = ALL.iter().find(|b| b.command == Command::New).unwrap();
    for text in [
        "C", "Shift+C", "Ctrl+C", "Ctrl+D", "Ctrl+Z", "Alt+Tab", "Enter", "Escape",
    ] {
        let c = Chord::parse(text).unwrap();
        assert!(
            new.check(&cfg, c, crate::Language::English).is_err(),
            "{text}"
        );
    }
}

#[test]
fn exporting_a_profile_cannot_replace_active_settings_or_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let history = dir.path().join("command-history.json");
    let cfg = Settings::default();
    for protected in [&path, &history] {
        std::fs::write(protected, "keep").unwrap();
        assert!(cfg.export_shortcuts(protected, Some(&path)).is_err());
        assert_eq!(std::fs::read_to_string(protected).unwrap(), "keep");
    }
    cfg.export_shortcuts(&dir.path().join("keys.json"), Some(&path))
        .unwrap();
}

mod input;
