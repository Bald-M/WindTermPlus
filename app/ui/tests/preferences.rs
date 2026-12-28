use super::*;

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
fn preference_grip_resizes_about_the_center_and_keeps_the_language_draft() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(temp.path().join("settings.json"));
    app.run(&ctx, Command::Settings);
    for label in ["Appearance", "English", "简体中文"] {
        click_label(&ctx, &mut app, label);
    }
    let apply = |app: &mut TerminalApp| {
        for _ in 0..3 {
            window_frame(&ctx, app, vec![]);
        }
        label_rect(&window_frame(&ctx, app, vec![]), "Apply")
            .unwrap()
            .center()
    };
    let initial = apply(&mut app);
    let event = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut from = initial;
    for (delta, shift) in [
        (vec2(48., 24.), vec2(48., 24.)),
        (vec2(-150., -90.), vec2(-14., 0.)),
    ] {
        let grip = from + vec2(43., 15.);
        let to = grip + delta;
        window_frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(grip), event(grip, true)],
        );
        window_frame(&ctx, &mut app, vec![Event::PointerMoved(to)]);
        window_frame(&ctx, &mut app, vec![event(to, false)]);
        from = apply(&mut app);
        assert_eq!(from - initial, shift);
        assert_eq!(app.cfg.language, crate::Language::English);
    }
    click_label(&ctx, &mut app, "Apply");
    assert!(app.dialog.is_none());
    assert_eq!(app.cfg.language, crate::Language::SimplifiedChinese);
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
fn search_selection_changes_only_the_previous_and_current_provider_icons() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Settings);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(368., 165.));
    let icons = |app: &mut TerminalApp| {
        let frame = window_frame(&ctx, app, vec![Event::PointerGone]);
        [
            "Google",
            "Bing",
            "Github",
            "Stackoverflow",
            "Wikipedia",
            "DuckDuckGo",
        ]
        .map(|name| {
            let point = label_rect(&frame, name).unwrap().left_center() - vec2(14., 0.);
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh)
                        if mesh.calc_bounds().size() == vec2(16., 16.)
                            && mesh.calc_bounds().contains(point) =>
                    {
                        Some(mesh.texture_id)
                    }
                    _ => None,
                })
                .expect(name)
        })
    };
    let initial = icons(&mut app);
    click_label(&ctx, &mut app, "Bing");
    let selected = icons(&mut app);
    assert_ne!(initial[0], selected[0]);
    assert_ne!(initial[1], selected[1]);
    assert_eq!(initial[2..], selected[2..]);
    click_label(&ctx, &mut app, "Google");
    assert_eq!(initial, icons(&mut app));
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
        "Service",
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
