use super::*;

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
fn shell_folder_precedes_saved_sessions_without_hiding_them_when_collapsed() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.docks.shells = vec![Shell::Sh];
    app.cfg.servers.push(Server {
        host: "sample.example.test".into(),
        name: "Sample".into(),
        ..Default::default()
    });
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let folder = label_rect(&frame, "Shell sessions").unwrap();
    let saved = label_rect(&frame, "Sample").unwrap();
    assert_eq!(saved.top() - folder.top(), widgets::ROW_HEIGHT);
    assert_eq!(saved.left(), folder.left());

    window_click(&ctx, &mut app, folder.center());
    let expanded = window_frame(&ctx, &mut app, vec![]);
    let moved = label_rect(&expanded, "Sample").unwrap();
    assert_eq!(moved.top() - saved.top(), widgets::ROW_HEIGHT);
    window_click(&ctx, &mut app, folder.center());
    let collapsed = window_frame(&ctx, &mut app, vec![]);
    assert_eq!(label_rect(&collapsed, "Sample"), Some(saved));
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
                env: Vec::new(),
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
        (egui::pos2(950., 70.), "粘贴"),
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
        assert_eq!(app.active().unwrap().inputs.get(), 0);
        assert!(app.dialog.is_none());
    }
}

#[test]
fn each_main_split_has_a_local_toolbar_and_close_target() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::New);
    let left = app.desk.active_id().unwrap();
    // The tab is as wide as the name of its shell.
    app.desk.panes.get_mut(&left).unwrap().target =
        Target::Local(Shell::Zsh, std::env::temp_dir(), Default::default());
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
fn menu_bar_hides_shortcuts_for_enabled_and_disabled_actions() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    click_label(&ctx, &mut app, "Session");
    let menu = window_frame(&ctx, &mut app, vec![]);
    for label in ["New Session", "Save Session", "Exit"] {
        assert!(label_rect(&menu, label).is_some(), "{label}");
    }
    for keys in ["Meta+N", "Meta+S", "Alt+F4", "Meta+T"] {
        assert!(label_rect(&menu, &command::keys(keys)).is_none(), "{keys}");
    }
    click_label(&ctx, &mut app, "Window");
    let menu = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&menu, "Split View Horizontally").is_some());
    assert!(label_rect(&menu, &command::keys("Meta+D")).is_none());
}

#[test]
fn zoom_submenu_hides_hints_but_clicks_and_shortcuts_still_zoom() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    click_label(&ctx, &mut app, "View");
    let menu = window_frame(&ctx, &mut app, vec![]);
    let zoom = label_rect(&menu, "Zoom").unwrap().center();
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![Event::PointerMoved(zoom)]);
    }
    let submenu = window_frame(&ctx, &mut app, vec![]);
    let zoom_in = label_rect(&submenu, "Zoom In").unwrap();
    assert!(label_rect(&submenu, &command::keys("Meta+=")).is_none());
    let before = app.cfg.font_size;
    window_click(&ctx, &mut app, zoom_in.center());
    assert!(app.cfg.font_size > before);
    let modifiers = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD
    } else {
        Modifiers::CTRL | Modifiers::SHIFT
    };
    send(
        &ctx,
        &mut app,
        vec![Event::Key {
            key: Key::Minus,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
    );
    assert_eq!(app.cfg.font_size, before);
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

#[test]
fn resources_toggle_preserves_the_underlying_docks() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let id = open_main_with_cat(&ctx, &mut app, dir.path());
    let layout = app.docks.layout.visible;
    assert!(
        label_rect(
            &window_frame(&ctx, &mut app, vec![]),
            resources::label(app.cfg.language)
        )
        .is_none()
    );
    // Attach a waiting monitor to the isolated PTY without making a connection.
    let pane = app.desk.panes.get_mut(&id).unwrap();
    pane.target = Target::Remote(Protocol::Ssh, Server::default());
    pane.session.as_mut().unwrap().monitor = crate::monitor::Monitor::prepare(&mut Launch {
        env: Vec::new(),
        profile: Default::default(),
        program: "/usr/bin/ssh".into(),
        args: vec![],
        cwd: dir.path().into(),
    });
    let button = label_rect(
        &window_frame(&ctx, &mut app, vec![]),
        resources::label(app.cfg.language),
    )
    .unwrap();
    window_click(&ctx, &mut app, button.center());
    let waiting = "等待 SSH 登录和首次采样…";
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, waiting).is_some());
    app.run(&ctx, Command::ToggleSidebar);
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, waiting).is_none());
    assert!(label_rect(&frame, "资源管理器").is_none());
    app.run(&ctx, Command::ToggleSidebar);
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, waiting).is_some());
    window_click(&ctx, &mut app, button.center());
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, "资源管理器").is_some());
    assert_eq!(app.docks.layout.visible, layout);
}

#[test]
fn title_pin_keeps_the_window_on_top_until_clicked_again() {
    for (width, x) in [(1160., 912.), (650., 528.)] {
        let (ctx, mut app) = desk_without_shell(crate::Language::English);
        let size = vec2(width, 740.);
        for _ in 0..3 {
            sized_frame(&ctx, &mut app, size, vec![]);
        }
        for (on, level) in [
            (true, egui::WindowLevel::AlwaysOnTop),
            (false, egui::WindowLevel::Normal),
        ] {
            let click = click_and_type(egui::pos2(x, 15.), vec![]);
            let out = sized_frame(&ctx, &mut app, size, click);
            assert_eq!(app.on_top, on, "width {width}");
            assert!(
                out.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::WindowLevel(level))
            );
        }
    }
}

#[test]
fn quitting_asks_with_no_as_the_default_and_remembers_only_a_yes() {
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(path.clone());
    open_main_with_cat(&ctx, &mut app, dir.path());
    let again = "Don't show this message again";

    for answer in [Key::Enter, Key::N, Key::Escape] {
        app.run(&ctx, Command::Quit);
        click_label(&ctx, &mut app, again);
        assert!(matches!(
            app.dialog,
            Some(Dialog::Quit { silence: true, .. })
        ));
        for events in [vec![], vec![key(answer)], vec![], vec![]] {
            window_frame(&ctx, &mut app, events);
        }
        assert!(app.dialog.is_none(), "{answer:?}");
        assert!(!app.quitting && app.cfg.interface.confirm_quit);
    }

    // Enter also declines before anything in the window was clicked.
    app.run(&ctx, Command::Quit);
    for events in [vec![], vec![], vec![key(Key::Enter)], vec![]] {
        window_frame(&ctx, &mut app, events);
    }
    assert!(app.dialog.is_none() && !app.quitting);

    app.run(&ctx, Command::Quit);
    click_label(&ctx, &mut app, again);
    click_label(&ctx, &mut app, "Yes");
    assert!(app.quitting);
    assert!(!Settings::read(&path).unwrap().interface.confirm_quit);
}

#[test]
fn staying_after_quit_returns_to_the_unsaved_dialog() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let id = open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::Rename(id));
    let Some(Dialog::Rename { name, .. }) = &mut app.dialog else {
        panic!("no rename dialog");
    };
    *name = "draft".into();
    let kept = |app: &TerminalApp| matches!(&app.dialog, Some(Dialog::Rename { name, .. }) if name == "draft");
    // A second request must not bury the first question.
    app.run(&ctx, Command::Quit);
    app.run(&ctx, Command::Quit);
    assert!(matches!(app.dialog, Some(Dialog::Quit { .. })));
    click_label(&ctx, &mut app, "No");
    window_frame(&ctx, &mut app, vec![]);
    assert!(kept(&app) && !app.quitting);

    // The dialog only takes the pointer once its size is known.
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(20., 700.));
    window_frame(&ctx, &mut app, vec![]);
    assert!(kept(&app), "a click outside discarded the draft");
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    window_frame(&ctx, &mut app, vec![escape]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.dialog.is_none());
}
