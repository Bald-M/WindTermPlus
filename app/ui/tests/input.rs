use super::*;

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

#[cfg(target_os = "linux")]
#[test]
fn control_c_interrupts_and_alt_is_meta_outside_macos() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "stty raw -echo; printf READY; dd bs=1 count=4 2>/dev/null | od -An -tx1; sleep 5",
        ],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "READY");
    for (event, modifiers) in [
        (Event::Copy, Modifiers::CTRL | Modifiers::SHIFT),
        (Event::Copy, Modifiers::CTRL),
        (Event::Cut, Modifiers::CTRL),
        (Event::Text("b".into()), Modifiers::ALT),
    ] {
        let mut raw = RawInput {
            events: vec![event],
            modifiers,
            ..Default::default()
        };
        app.keyboard(&ctx, &mut raw);
    }
    wait_for_text(&app, "03 18 1b 62");
}

#[cfg(target_os = "linux")]
#[test]
fn window_shortcuts_work_while_the_command_bar_has_focus() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::FocusCommandBar);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(TerminalApp::editing(&ctx));
    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL | Modifiers::SHIFT,
    };
    let panes = app.desk.panes.len();
    let mut raw = RawInput {
        events: vec![press(Key::T), press(Key::A)],
        ..Default::default()
    };
    app.keyboard(&ctx, &mut raw);
    assert_eq!(app.desk.panes.len(), panes + 1);
    assert_eq!(raw.events, [press(Key::A)]);
}

#[cfg(target_os = "macos")]
#[test]
fn the_shortcut_to_paste_the_selection_is_not_a_copy() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "echo READY; read -r text; echo GOT:$text"],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "READY");
    app.active().unwrap().find("READY", false, false);
    let mut raw = RawInput {
        modifiers: Modifiers::MAC_CMD | Modifiers::SHIFT,
        events: vec![Event::Cut, enter()],
        ..Default::default()
    };
    app.keyboard(&ctx, &mut raw);
    wait_for_text(&app, "GOT:READY");
    let output = ctx.run(Default::default(), |_| {});
    let copies = |c: &egui::OutputCommand| matches!(c, egui::OutputCommand::CopyText(_));
    assert!(!output.platform_output.commands.iter().any(copies));
}

#[cfg(target_os = "macos")]
#[test]
fn shortcuts_missing_from_the_native_menu_work_beside_the_find_bar() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::Find);
    let press = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let command = Modifiers::MAC_CMD | Modifiers::COMMAND;
    // The native menu serves the second one, and the editor the third.
    let rest = [
        press(Key::B, command),
        press(Key::ArrowLeft, command | Modifiers::SHIFT),
    ];
    let mut events = vec![press(Key::F3, command)];
    events.extend(rest.clone());
    let mut raw = RawInput {
        events,
        ..Default::default()
    };
    app.keyboard(&ctx, &mut raw);
    assert_eq!(raw.events, rest);
}
