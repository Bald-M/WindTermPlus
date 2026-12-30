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
    assert!(label_rect(&cursor, "闪烁:(B)").is_some());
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
        "Local MCP Server",
        "New Local Shell",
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

fn texts(output: &egui::FullOutput) -> std::collections::BTreeSet<String> {
    let visible = |s: &&egui::epaint::ClippedShape| s.clip_rect.is_positive();
    output
        .shapes
        .iter()
        .filter(visible)
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

fn preference_pages(language: crate::Language) -> std::collections::BTreeSet<String> {
    let (ctx, mut app) = desk_without_shell(language);
    let mut seen = texts(&window_frame(&ctx, &mut app, vec![]));
    app.run(&ctx, Command::Settings);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    for n in 0..21 {
        window_click(&ctx, &mut app, egui::pos2(369., 93. + n as f32 * 24.));
        seen.extend(texts(&window_frame(&ctx, &mut app, vec![])));
    }
    seen
}

#[test]
fn every_preferences_page_uses_one_language() {
    let english = preference_pages(crate::Language::English);
    let chinese = preference_pages(crate::Language::SimplifiedChinese);
    let is_chinese = |c: char| ('\u{4e00}'..='\u{9fff}').contains(&c);
    let leaked: Vec<_> = english
        .iter()
        .filter(|s| s.contains(is_chinese) && *s != "简体中文")
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
    // The original leaves "WindTerm Issues" as it is in Chinese too.
    // Names, addresses and values that are the same in both languages.
    let same = [
        "dige-black",
        "Roboto Mono",
        "user@host:~$",
        "OpenAI",
        "Codex",
        "Claude Code",
        "Google",
        "Bing",
        "Github",
        "Stackoverflow",
        "Wikipedia",
        "DuckDuckGo",
        "Cmd+",
        "Ctrl+",
        "⌘Enter",
        "Alt+",
        "http",
        "gpt-",
        "80, 100",
        "1.",
        "Shell",
        "WindTerm Issues",
    ];
    let untranslated: Vec<_> = english
        .intersection(&chinese)
        .filter(|s| s.chars().filter(char::is_ascii_alphabetic).count() > 2)
        .filter(|s| !same.iter().any(|name| s.starts_with(name)))
        .collect();
    assert!(untranslated.is_empty(), "{untranslated:?}");
}

#[test]
fn a_theme_is_previewed_until_it_is_applied_or_cancelled() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.start_dir.clear();
    app.path = Some(path.clone());
    let choose = |app: &mut TerminalApp, button: &str| {
        app.run(&ctx, Command::Settings);
        for label in ["Appearance", "dige-black", "dige-white"] {
            click_label(&ctx, app, label);
        }
        window_frame(&ctx, app, vec![]);
        assert!(!ctx.style().visuals.dark_mode);
        assert_eq!(app.cfg.theme, crate::Theme::Dark);
        click_label(&ctx, app, button);
        window_frame(&ctx, app, vec![]);
    };
    choose(&mut app, "Cancel");
    assert!(ctx.style().visuals.dark_mode);
    assert!(!path.exists());
    choose(&mut app, "Apply");
    assert!(!ctx.style().visuals.dark_mode);
    // The next start.
    let ctx = Context::default();
    let mut app = TerminalApp::start(&ctx, Settings::read(&path).unwrap(), Some(path));
    window_frame(&ctx, &mut app, vec![]);
    assert!(!ctx.style().visuals.dark_mode);
}

#[test]
fn theme_and_language_are_saved_together_and_restored_at_the_next_start() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    std::fs::write(&path, r#"{"future": 1, "interface": {"future": 2}}"#).unwrap();
    let ctx = Context::default();
    let mut app = TerminalApp::start(&ctx, Settings::read(&path).unwrap(), Some(path.clone()));
    app.run(&ctx, Command::Settings);
    for label in [
        "Appearance",
        "dige-black",
        "dige-white",
        "English",
        "简体中文",
        "Apply",
    ] {
        click_label(&ctx, &mut app, label);
    }
    let file: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["future"], 1);
    assert_eq!(file["interface"]["future"], 2);
    let ctx = Context::default();
    let mut app = TerminalApp::start(&ctx, Settings::read(&path).unwrap(), Some(path));
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, "资源管理器").is_some());
    assert!(!ctx.style().visuals.dark_mode);
}

#[test]
fn the_language_changes_neither_the_environment_nor_names_given_by_the_user() {
    let settings = |language| Settings {
        language,
        servers: vec![Server {
            host: "test.invalid".into(),
            ..Default::default()
        }],
        ..Settings::default()
    };
    let [english, chinese] =
        [crate::Language::English, crate::Language::SimplifiedChinese].map(settings);
    let launch = |cfg: &Settings| {
        let local =
            crate::connection::Target::Local(cfg.shell, std::env::temp_dir(), Default::default());
        let remote = crate::connection::Target::Remote(
            crate::connection::Protocol::Ssh,
            cfg.servers[0].clone(),
        );
        [local, remote].map(|target| format!("{:?}", target.launch().unwrap()))
    };
    assert_eq!(launch(&english), launch(&chinese));
    assert_eq!(english.servers[0].label(), chinese.servers[0].label());
}

#[test]
fn restore_defaults_waits_for_apply_and_keeps_the_language() {
    let (ctx, mut app) = desk_without_shell(crate::Language::SimplifiedChinese);
    app.cfg.start_dir.clear();
    app.cfg.theme = crate::Theme::Light;
    app.cfg.interface.caret_line = false;
    let before = app.cfg.clone();
    app.run(&ctx, Command::Settings);
    click_label(&ctx, &mut app, "恢复默认设置");
    assert_eq!(app.cfg, before);
    click_label(&ctx, &mut app, "取消");
    assert_eq!(app.cfg, before);
    app.run(&ctx, Command::Settings);
    click_label(&ctx, &mut app, "恢复默认设置");
    click_label(&ctx, &mut app, "应用设置");
    assert_eq!(app.cfg.theme, crate::Theme::Dark);
    assert!(app.cfg.interface.caret_line);
    assert_eq!(app.cfg.language, crate::Language::SimplifiedChinese);
}

#[test]
fn a_failed_save_keeps_the_dialog_open_and_the_settings_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let blocked = temp.path().join("file");
    std::fs::write(&blocked, "").unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.start_dir.clear();
    app.path = Some(blocked.join("settings.json"));
    app.run(&ctx, Command::Settings);
    for label in ["Appearance", "dige-black", "dige-white", "Apply"] {
        click_label(&ctx, &mut app, label);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(texts(&frame).iter().any(|s| s.contains("Cannot")));
    assert!(matches!(app.dialog, Some(Dialog::Preferences { .. })));
    assert_eq!(app.cfg.theme, crate::Theme::Dark);
}

#[test]
fn search_engines_are_added_reordered_and_removed_in_the_draft() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.start_dir.clear();
    let names = |app: &TerminalApp| -> Vec<String> {
        let Some(Dialog::Preferences { draft, .. }) = &app.dialog else {
            panic!("Preferences closed")
        };
        let engines = draft.search_engines.iter();
        engines.map(|engine| engine.name.clone()).collect()
    };
    app.run(&ctx, Command::Settings);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(369., 165.));
    // The footer below the list, from its left edge.
    let foot = |x: f32| egui::pos2(494. + x, 345.);
    window_click(&ctx, &mut app, foot(10.));
    for _ in 0..2 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("Mine".into())]);
    // The address is not valid yet, so neither OK nor a click outside does anything.
    click_label(&ctx, &mut app, "OK");
    window_click(&ctx, &mut app, egui::pos2(500., 100.));
    let field = label_rect(
        &window_frame(&ctx, &mut app, vec![]),
        "URL with {q} in place of query:",
    )
    .unwrap();
    window_click(&ctx, &mut app, field.center() + vec2(0., 26.));
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("https://example.test/?q={q}".into())],
    );
    click_label(&ctx, &mut app, "OK");
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(names(&app).len(), 7);
    assert_eq!(names(&app)[6], "Mine");
    // The new row is selected.
    window_click(&ctx, &mut app, foot(48.));
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(names(&app)[5], "Mine");
    window_click(&ctx, &mut app, foot(29.));
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.cfg.search_engines, crate::SearchEngine::defaults());
    assert!(!names(&app).contains(&"Mine".to_owned()));
    // Escape closes the sheet, not Preferences.
    window_click(&ctx, &mut app, foot(340.));
    for _ in 0..2 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let frame = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&frame, "Search engine:").is_none());
    assert!(label_rect(&frame, "Search Engines").is_some());
}

#[test]
fn an_unfinished_engine_sheet_does_not_survive_the_dialog() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let open = |app: &mut TerminalApp| {
        app.run(&ctx, Command::Settings);
        for _ in 0..3 {
            window_frame(&ctx, app, vec![]);
        }
        window_click(&ctx, app, egui::pos2(369., 165.));
    };
    open(&mut app);
    window_click(&ctx, &mut app, egui::pos2(504., 345.));
    let shown = |app: &mut TerminalApp| {
        for _ in 0..2 {
            window_frame(&ctx, app, vec![]);
        }
        label_rect(&window_frame(&ctx, app, vec![]), "Search engine:").is_some()
    };
    assert!(shown(&mut app));
    // Quitting replaces the dialog without closing the sheet.
    app.dialog = None;
    open(&mut app);
    assert!(!shown(&mut app));
}

#[test]
fn saved_commands_can_be_cleared_after_saving_is_turned_off() {
    let temp = tempfile::tempdir().unwrap();
    let (_, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(temp.path().join("settings.json"));
    assert!(!app.saved_commands());
    let file = temp.path().join("command-history.json");
    std::fs::write(&file, r#"[{"scope":{"Local":"Sh"},"text":"ls"}]"#).unwrap();
    assert!(!app.cfg.save_command_history && app.saved_commands());
    app.clear_saved_commands().unwrap();
    assert!(!app.saved_commands());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[]");
}

#[test]
fn history_limits_take_effect_when_they_are_applied() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let file = temp.path().join("command-history.json");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let entry = |text: &str, days: u64| {
        let time = now - days * 24 * 60 * 60;
        serde_json::json!({"scope": {"Local": "Sh"}, "text": text, "time": time})
    };
    let list = serde_json::json!([entry("today", 0), entry("last week", 7)]);
    std::fs::write(&file, list.to_string()).unwrap();
    let ctx = Context::default();
    let mut settings = Settings {
        save_command_history: true,
        start_dir: "invalid".into(),
        ..Default::default()
    };
    let mut app = TerminalApp::start(&ctx, settings.clone(), Some(path));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), list.to_string());
    settings.interface.history_days = 1;
    app.save(&ctx, settings).unwrap();
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("today") && !saved.contains("last week"));
}

#[test]
fn hovering_opens_a_tab_once_and_never_undoes_the_keyboard() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::New);
    let first = app.desk.active_id().unwrap();
    app.run(&ctx, Command::New);
    let second = app.desk.active_id().unwrap();
    assert_ne!(first, second);
    app.dialog = None;
    let mut time = 0.;
    let mut frame = |app: &mut TerminalApp, seconds: f64, to: Option<Pos2>| {
        time += seconds;
        use eframe::App;
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1160., 740.))),
            time: Some(time),
            events: to.map(Event::PointerMoved).into_iter().collect(),
            ..Default::default()
        };
        app.raw_input_hook(&ctx, &mut raw);
        ctx.run(raw, |ctx| {
            app.update(ctx, &mut eframe::Frame::_new_kittest())
        })
    };
    for _ in 0..4 {
        frame(&mut app, 0.1, None);
    }
    let output = frame(&mut app, 0.1, None);
    // The bottom dock has a tab of its own with the same name, which depends on
    // the login shell.
    let tab = output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text().starts_with("1.") => {
            let center = t.visual_bounding_rect().center();
            (center.y < 60.).then_some(center)
        }
        _ => None,
    });
    let tab = tab.unwrap();
    frame(&mut app, 0.1, Some(tab));
    assert_eq!(app.desk.active_id(), Some(second));
    for _ in 0..4 {
        frame(&mut app, 0.1, None);
    }
    assert_eq!(app.desk.active_id(), Some(first));
    // The pointer still rests on the first tab.
    app.run(&ctx, Command::Focus(second));
    for _ in 0..10 {
        frame(&mut app, 0.1, None);
    }
    assert_eq!(app.desk.active_id(), Some(second));
}

#[test]
fn mcp_connectors_has_localized_access_and_agent_controls() {
    for (language, labels) in [
        (
            crate::Language::English,
            [
                "MCP Connectors",
                "Session Access",
                "Enable MCP for this window",
                "Refresh",
            ],
        ),
        (
            crate::Language::SimplifiedChinese,
            ["MCP 连接器", "会话权限", "为此窗口启用 MCP", "刷新"],
        ),
    ] {
        let (ctx, mut app) = desk_without_shell(language);
        app.run(&ctx, Command::Settings);
        click_label(&ctx, &mut app, labels[0]);
        let out = window_frame(&ctx, &mut app, vec![]);
        for label in labels.into_iter().chain(["Codex", "Claude Code"]) {
            assert!(label_rect(&out, label).is_some(), "missing {label}");
        }
    }
}

#[test]
fn terminal_font_selection_survives_restart_and_theme_override() {
    use crate::TerminalFont;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("settings.json");
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(path.clone());
    app.run(&ctx, Command::Settings);
    for label in [
        "Font",
        "Prefer theme fonts",
        "Roboto Mono",
        "JetBrains Mono",
        "Apply",
    ] {
        click_label(&ctx, &mut app, label);
    }
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.cfg.interface.font_face(), TerminalFont::JetBrainsMono);
    let mut opt = Settings::read(&path).unwrap().interface;
    assert_eq!(opt.font_face(), TerminalFont::JetBrainsMono);
    opt.theme_fonts = true;
    assert_eq!(opt.font_face(), TerminalFont::RobotoMono);
    opt.theme_fonts = false;
    assert_eq!(opt.font_face(), TerminalFont::JetBrainsMono);
}

#[test]
fn optional_terminal_fonts_cover_printable_ascii_at_one_width() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    window_frame(&ctx, &mut app, vec![]);
    ctx.fonts_mut(|fonts| {
        for &(face, name) in theme::TERMINAL_FONTS {
            if face == crate::TerminalFont::RobotoMono {
                continue;
            }
            let font = egui::FontId::new(13., face.family());
            let width = fonts.glyph_width(&font, 'M');
            assert!(width > 0.);
            for ch in ' '..='~' {
                assert!(fonts.has_glyph(&font, ch), "{name}: {ch}");
                assert_eq!(fonts.glyph_width(&font, ch), width, "{name}: {ch}");
            }
        }
    });
}
