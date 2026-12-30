use super::*;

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
fn dragging_the_session_grip_keeps_the_draft_and_cancel_button_usable() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    let start = egui::pos2(894., 682.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for (delta, expected) in [
        (vec2(35., 13.), vec2(710., 662.)),
        (vec2(-250., -200.), vec2(640., 636.)),
        (vec2(262., 56.), vec2(1154., 717.)),
    ] {
        app.run(&ctx, Command::Connect);
        let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
            panic!("expected a new session");
        };
        draft.host = "resize.example.test".into();
        click_label(&ctx, &mut app, "Authentication");
        for _ in 0..3 {
            window_frame(&ctx, &mut app, vec![]);
        }
        let end = start + delta;
        window_frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        window_frame(&ctx, &mut app, vec![Event::PointerMoved(end)]);
        window_frame(&ctx, &mut app, vec![button(end, false)]);
        let Some(Dialog::Server { draft, form, .. }) = &app.dialog else {
            panic!("resizing dismissed the dialog");
        };
        assert_eq!(draft.host, "resize.example.test");
        assert_eq!(form.window.requested, expected);
        let out = window_frame(&ctx, &mut app, vec![]);
        let name = "Attempt keyboard-interactive authentication";
        assert!(
            out.shapes.iter().any(|s| {
                matches!(&s.shape, egui::Shape::Text(t)
                if t.galley.text() == name && s.clip_rect.contains_rect(t.visual_bounding_rect()))
            }),
            "clipped {name} at {expected:?}"
        );
        for (from, expanded) in [(expected, true), (vec2(1154., 717.), false)] {
            let green = egui::pos2(580., 370.) - from * 0.5 + vec2(54., 14.);
            window_click(&ctx, &mut app, green);
            for _ in 0..3 {
                window_frame(&ctx, &mut app, vec![]);
            }
            let Some(Dialog::Server { form, .. }) = &app.dialog else {
                panic!("zoom dismissed the dialog");
            };
            assert_eq!(form.window.expanded, expanded);
            let target = if expanded {
                vec2(1154., 717.)
            } else {
                expected
            };
            assert_eq!(form.window.visible(ctx.content_rect().size()), target);
        }
        click_label(&ctx, &mut app, "Cancel");
        assert!(app.dialog.is_none());
        assert!(app.cfg.servers.is_empty());
    }
}

#[test]
fn dragging_in_a_short_viewport_preserves_the_requested_height_after_restore() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Connect);
    let extent = vec2(950., 440.);
    for _ in 0..3 {
        sized_frame(&ctx, &mut app, extent, vec![]);
    }
    let out = sized_frame(&ctx, &mut app, extent, vec![]);
    let grip = label_rect(&out, "Connect").unwrap().center() + vec2(43., 15.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let end = grip + vec2(20., 0.);
    sized_frame(
        &ctx,
        &mut app,
        extent,
        vec![Event::PointerMoved(grip), button(grip, true)],
    );
    sized_frame(&ctx, &mut app, extent, vec![Event::PointerMoved(end)]);
    sized_frame(&ctx, &mut app, extent, vec![button(end, false)]);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let Some(Dialog::Server { form, .. }) = &app.dialog else {
        panic!("resizing dismissed the dialog");
    };
    assert_eq!(
        form.window.visible(ctx.content_rect().size()),
        vec2(680., 636.)
    );
}

#[test]
fn horizontal_resizing_with_a_validation_error_keeps_the_height() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Connect);
    let Some(Dialog::Server { error, .. }) = &mut app.dialog else {
        panic!("expected a new session");
    };
    *error = "Invalid port".into();
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let grip = label_rect(&out, "Connect").unwrap().center() + vec2(43., 15.);
    window_frame(
        &ctx,
        &mut app,
        vec![
            Event::PointerMoved(grip),
            Event::PointerButton {
                pos: grip,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    for offset in [10., 18., 26.] {
        let pos = grip + vec2(offset, 0.);
        window_frame(&ctx, &mut app, vec![Event::PointerMoved(pos)]);
        let Some(Dialog::Server { form, .. }) = &app.dialog else {
            panic!("resizing dismissed the dialog");
        };
        assert_eq!(form.window.requested, vec2(640. + offset * 2., 636.));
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

/// Fills in the New Session window and presses Connect.
fn connect_to(ctx: &Context, app: &mut TerminalApp, user: &str, identity: &str) {
    app.run(ctx, Command::Connect);
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!("expected a new session");
    };
    draft.host = "host.invalid".into();
    draft.name = "pi".into();
    draft.user = user.into();
    draft.identity = identity.into();
    click_label(ctx, app, "Connect");
    for _ in 0..3 {
        window_frame(ctx, app, vec![]);
    }
}

fn login_desk(dir: &std::path::Path) -> (Context, TerminalApp) {
    let (ctx, mut app) = desk_in("/bin/cat", &[], dir.into(), crate::Language::English);
    app.path = Some(dir.join("settings.json"));
    (ctx, app)
}

#[test]
fn connecting_asks_for_the_missing_user_name_and_password() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = login_desk(temp.path());
    connect_to(&ctx, &mut app, "", "");
    assert!(matches!(app.dialog, Some(Dialog::Login(_))));
    assert_eq!(app.desk.tabs.len(), 1);
    assert!(app.cfg.servers.is_empty());

    // The user name is required, and nothing opens without it.
    window_frame(&ctx, &mut app, vec![enter()]);
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "Enter a user name.").is_some());
    assert_eq!(app.desk.tabs.len(), 1);

    click_label(&ctx, &mut app, "Cancel");
    assert!(
        matches!(&app.dialog, Some(Dialog::Server { draft, .. }) if draft.host == "host.invalid")
    );
    click_label(&ctx, &mut app, "Connect");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("alice".into())]);
    let tab = Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    // Past the two radio buttons.
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![tab.clone()]);
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("sample-secret".into())]);
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "sample-secret").is_none());
    assert!(label_rect(&page, &"•".repeat(13)).is_some());
    window_frame(&ctx, &mut app, vec![enter()]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.dialog.is_none());
    assert_eq!(app.desk.tabs.len(), 2);
    assert_eq!(app.cfg.servers.len(), 1);
    assert_eq!(app.cfg.servers[0].user, "alice");
    let saved = std::fs::read_to_string(app.path.as_ref().unwrap()).unwrap();
    assert!(saved.contains("alice") && !saved.contains("sample-secret"));
}

#[test]
fn a_known_user_only_chooses_a_password_or_a_private_key() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = login_desk(temp.path());
    connect_to(&ctx, &mut app, "alice", "");
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "User name").is_none());
    click_label(&ctx, &mut app, "Private key");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![enter()]);
    let page = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&page, "Choose a private key file.").is_some());
    assert_eq!(app.desk.tabs.len(), 1);

    let key = temp.path().join("key");
    std::fs::write(&key, "example").unwrap();
    let key = key.to_str().unwrap();
    click_label(&ctx, &mut app, "Private key");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text(key.into())]);
    window_frame(&ctx, &mut app, vec![enter()]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.dialog.is_none());
    assert_eq!(app.cfg.servers[0].identity, key);
    assert_eq!(app.desk.tabs.len(), 2);
}

#[test]
fn connecting_saves_a_complete_session_once() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = login_desk(temp.path());
    let path = app.path.clone().unwrap();
    let key = temp.path().join("key");
    std::fs::write(&key, "example").unwrap();
    let key = key.to_str().unwrap();
    // Nothing is missing, so there is nothing to ask.
    for tabs in [2, 3] {
        connect_to(&ctx, &mut app, "alice", key);
        assert!(app.dialog.is_none());
        assert_eq!(app.desk.tabs.len(), tabs);
        assert_eq!(app.cfg.servers.len(), 1);
        assert_eq!(app.cfg.servers[0].name, "pi");
        assert_eq!(Settings::read(&path).unwrap().servers, app.cfg.servers);
    }

    // A settings file that cannot be updated must not block the connection.
    std::fs::write(&path, "broken").unwrap();
    app.cfg.servers.clear();
    connect_to(&ctx, &mut app, "alice", key);
    assert_eq!(app.desk.tabs.len(), 4);
    assert!(app.cfg.servers.is_empty());
    assert!(app.notice.is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "broken");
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
fn ssh_sysmon_is_on_by_default_and_can_be_switched_off() {
    let temp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_in(
        "/bin/cat",
        &[],
        temp.path().into(),
        crate::Language::English,
    );
    app.run(&ctx, Command::Connect);
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let frame = window_frame(&ctx, &mut app, vec![]);
    let row = label_rect(&frame, "Sysmon:").unwrap();
    window_click(&ctx, &mut app, egui::pos2(598., row.center().y));
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!()
    };
    assert_eq!(draft.options.terminal.sysmon, Some(false));
    assert!(!Target::Remote(Protocol::Ssh, draft.clone()).show_sysmon());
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
    ] {
        assert!(label_rect(&menu, name).is_some(), "{name}");
    }
    for keys in ["Return", "Meta+D", "Del", "Alt+Return"] {
        assert!(label_rect(&menu, &command::keys(keys)).is_none(), "{keys}");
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
    let arrow = frame.shapes.iter().find_map(|s| {
        let mark = s.shape.visual_bounding_rect();
        let at = mark.center();
        (mark.size() == vec2(4., 8.) && at.x > open.right() && open.y_range().contains(at.y))
            .then_some(at)
    });
    window_click(&ctx, &mut app, arrow.unwrap());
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
        window_click(&ctx, &mut app, egui::pos2(884., 363.));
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
fn undo_cannot_copy_an_identity_path_from_a_different_platform() {
    use crate::connection::Platform;
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Connect);
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!("missing editor")
    };
    *draft.identity_for(Platform::Mac) = "mac-example".into();
    *draft.identity_for(Platform::Linux) = "linux-example".into();
    click_label(&ctx, &mut app, "Authentication");
    click_label(&ctx, &mut app, "macOS");
    let frame = window_frame(&ctx, &mut app, vec![]);
    let caption = label_rect(&frame, "Identity file for authentication:").unwrap();
    window_click(&ctx, &mut app, caption.center() + vec2(0., 26.));
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::End, Modifiers::NONE),
            Event::Text("-changed".into()),
        ],
    );
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!("missing editor")
    };
    assert_eq!(draft.identity_for(Platform::Mac), "mac-example-changed");
    assert_eq!(draft.identity_for(Platform::Linux), "linux-example");
    // Leave the edit stable for over one second of simulated frame time.
    for _ in 0..65 {
        window_frame(&ctx, &mut app, vec![]);
    }
    for tab in ["Linux", "macOS"] {
        click_label(&ctx, &mut app, tab);
        assert!(TerminalApp::editing(&ctx));
        window_frame(&ctx, &mut app, vec![key(Key::Z, Modifiers::COMMAND)]);
        let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
            panic!("missing editor")
        };
        assert_eq!(draft.identity_for(Platform::Linux), "linux-example");
        let expected = if tab == "Linux" {
            "mac-example-changed"
        } else {
            "mac-example"
        };
        assert_eq!(draft.identity_for(Platform::Mac), expected);
    }
    click_label(&ctx, &mut app, "Cancel");
    app.run(&ctx, Command::Connect);
    click_label(&ctx, &mut app, "Authentication");
    click_label(&ctx, &mut app, "macOS");
    window_click(&ctx, &mut app, caption.center() + vec2(0., 26.));
    assert!(TerminalApp::editing(&ctx));
    window_frame(&ctx, &mut app, vec![key(Key::Z, Modifiers::COMMAND)]);
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!("missing editor")
    };
    assert!(draft.identity_for(Platform::Mac).is_empty());
}

#[test]
fn light_order_list_distinguishes_hover_from_selection() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.theme = crate::Theme::Light;
    app.run(&ctx, Command::Connect);
    click_label(&ctx, &mut app, "Ciphers");
    let frame = window_frame(&ctx, &mut app, vec![]);
    let item = "aes256-ctr";
    let at = label_rect(&frame, item).unwrap().center();
    let hovered = window_frame(&ctx, &mut app, vec![Event::PointerMoved(at)]);
    let ink = |name: &str| {
        hovered.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == name => {
                let color = t.galley.job.sections[0].format.color;
                Some(if color == egui::Color32::PLACEHOLDER {
                    t.fallback_color
                } else {
                    color
                })
            }
            _ => None,
        })
    };
    let p = Palette::new(false);
    assert_eq!(ink("aes256-gcm@openssh.com"), Some(p.tree_ink()));
    assert_eq!(ink(item), Some(p.text));
    window_click(&ctx, &mut app, at);
    let active = window_frame(&ctx, &mut app, vec![Event::PointerGone]);
    assert!(active.shapes.iter().any(|shape| matches!(
        &shape.shape, egui::Shape::Rect(r) if r.rect.contains(at) && r.fill == p.focused_selection()
    )));
}

#[test]
fn authentication_fields_dim_the_tree_and_browse_only_on_the_host() {
    use crate::connection::Platform;
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Connect);
    click_label(&ctx, &mut app, "Authentication");
    let selection = |app: &mut TerminalApp| {
        let frame = window_frame(&ctx, app, vec![Event::PointerGone]);
        let at = label_rect(&frame, "Authentication").unwrap().center();
        frame
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(r) if r.rect.height() == 24. && r.rect.contains(at) => {
                    Some(r.fill)
                }
                _ => None,
            })
            .unwrap()
    };
    let active = selection(&mut app);
    click_label(&ctx, &mut app, "Attempt password authentication");
    assert_ne!(selection(&mut app), active);
    for (tab, platform) in [
        ("macOS", Platform::Mac),
        ("Linux", Platform::Linux),
        ("Windows", Platform::Windows),
    ] {
        click_label(&ctx, &mut app, tab);
        let frame = window_frame(&ctx, &mut app, vec![]);
        if platform != Platform::Mac {
            assert!(TerminalApp::editing(&ctx), "lost path focus on {tab}");
        }
        assert_eq!(
            label_rect(&frame, "...").is_some(),
            platform == Platform::HOST
        );
        let caption = label_rect(&frame, "Identity file for authentication:").unwrap();
        window_click(&ctx, &mut app, caption.center() + vec2(0., 26.));
        window_frame(&ctx, &mut app, vec![Event::Text(format!("example-{tab}"))]);
    }
    click_label(&ctx, &mut app, "Authentication");
    assert_eq!(selection(&mut app), active);
    let Some(Dialog::Server { draft, .. }) = &mut app.dialog else {
        panic!("missing editor")
    };
    assert_eq!(draft.identity_for(Platform::Mac), "example-macOS");
    assert_eq!(draft.identity_for(Platform::Linux), "example-Linux");
    assert_eq!(draft.identity_for(Platform::Windows), "example-Windows");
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

fn undo(ctx: &Context, app: &mut TerminalApp) {
    let mut event = press(Key::Z);
    if let Event::Key { modifiers, .. } = &mut event {
        *modifiers = Modifiers::COMMAND;
    }
    window_frame(ctx, app, vec![event]);
}

fn press(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn opened(command: Command, language: crate::Language) -> (Context, TerminalApp) {
    let (ctx, mut app) = desk_without_shell(language);
    app.run(&ctx, command);
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    (ctx, app)
}

/// The topmost matching text inside the dialog. The menu bar, the sidebar and
/// the status bar repeat several of its words.
fn in_dialog(ctx: &Context, app: &mut TerminalApp, label: &str) -> Option<Rect> {
    let dialog = Rect::from_min_max(egui::pos2(260., 50.), egui::pos2(900., 690.));
    window_frame(ctx, app, vec![]);
    let out = window_frame(ctx, app, vec![]);
    out.shapes.iter().rev().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => {
            let rect = t.visual_bounding_rect().intersect(s.clip_rect);
            (rect.is_positive() && dialog.contains_rect(rect)).then_some(rect)
        }
        _ => None,
    })
}

fn shows(ctx: &Context, app: &mut TerminalApp, label: &str) -> bool {
    in_dialog(ctx, app, label).is_some()
}

fn choose(ctx: &Context, app: &mut TerminalApp, label: &str) {
    let rect = in_dialog(ctx, app, label).unwrap_or_else(|| panic!("missing {label}"));
    window_click(ctx, app, rect.center());
}

#[test]
fn arrow_keys_walk_fold_and_wrap_around_the_settings_tree() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    window_click(&ctx, &mut app, egui::pos2(342., 126.));
    for (key, caption) in [
        (Key::ArrowUp, "Upload directory:"),
        (Key::ArrowDown, "Host:"),
        (Key::ArrowDown, "Answer back:"),
        (Key::ArrowRight, "Bell styles:"),
        (Key::ArrowLeft, "Answer back:"),
    ] {
        window_frame(&ctx, &mut app, vec![press(key)]);
        assert!(shows(&ctx, &mut app, caption), "{key:?} to {caption}");
    }
    window_frame(&ctx, &mut app, vec![press(Key::ArrowLeft)]);
    assert!(!shows(&ctx, &mut app, "Bell"));
    window_frame(&ctx, &mut app, vec![press(Key::ArrowDown)]);
    assert!(shows(&ctx, &mut app, "Columns:"));
    window_frame(&ctx, &mut app, vec![press(Key::ArrowUp)]);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![press(Key::ArrowRight)]);
    assert!(shows(&ctx, &mut app, "Bell"));
}

#[test]
fn the_tree_is_one_tab_stop_before_the_page() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    window_click(&ctx, &mut app, egui::pos2(342., 126. + 3. * 24.));
    let before = window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![press(Key::Tab)]);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![press(Key::Space)]);
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("missing draft");
    };
    assert!(label_rect(&before, "Initial modes:").is_some());
    assert!(!draft.options.terminal.wrap, "Tab skipped the first field");
}

#[test]
fn enter_in_a_field_saves_the_defaults_and_escape_discards_them() {
    for (key, saved) in [(Key::Escape, false), (Key::Enter, true)] {
        let (ctx, mut app) = opened(Command::EditDefaults, crate::Language::English);
        app.cfg.start_dir.clear();
        let Some(Dialog::Server { form, .. }) = &mut app.dialog else {
            panic!("missing defaults");
        };
        form.directory.clear();
        choose(&ctx, &mut app, "Selection");
        let caption = in_dialog(&ctx, &mut app, "Word Separators:");
        window_click(
            &ctx,
            &mut app,
            caption.unwrap().left_center() + vec2(300., 26.),
        );
        window_frame(&ctx, &mut app, vec![Event::Text("~".into())]);
        window_frame(&ctx, &mut app, vec![press(key)]);
        window_frame(&ctx, &mut app, vec![]);
        assert_eq!(app.dialog.is_none(), saved || key == Key::Escape);
        let separators = &app.cfg.session_defaults.ssh.terminal.separators;
        assert_eq!(separators.is_some(), saved);
    }
}

#[test]
fn every_defaults_tab_offers_to_save_and_shows_only_shared_settings() {
    let (ctx, mut app) = opened(Command::EditDefaults, crate::Language::English);
    app.cfg.start_dir.clear();
    let Some(Dialog::Server { form, draft, .. }) = &mut app.dialog else {
        panic!("missing defaults");
    };
    form.directory.clear();
    draft.options.password = false;
    for (name, monitor) in [
        ("Shell", true),
        ("SSH", true),
        ("Telnet", false),
        ("Tcp", false),
        ("Serial", false),
    ] {
        choose(&ctx, &mut app, name);
        assert!(shows(&ctx, &mut app, "Charset:"), "{name}");
        assert!(!shows(&ctx, &mut app, "Host:"), "{name}");
        assert_eq!(shows(&ctx, &mut app, "Sysmon:"), monitor, "{name}");
    }
    choose(&ctx, &mut app, "Save");
    assert!(app.dialog.is_none());
    assert!(!app.cfg.session_defaults.ssh.password);
}

#[test]
fn unavailable_choices_are_listed_but_cannot_be_selected() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    choose(&ctx, &mut app, "Proxy");
    let jump = |app: &TerminalApp| {
        let Some(Dialog::Server { draft, .. }) = &app.dialog else {
            panic!("missing draft");
        };
        draft.options.jump_host.clone()
    };
    for (name, expected) in [
        ("Socks v5 proxy", None),
        ("Jump servers", Some(String::new())),
    ] {
        if !shows(&ctx, &mut app, name) {
            choose(&ctx, &mut app, "No proxy");
        }
        choose(&ctx, &mut app, name);
        assert_eq!(jump(&app), expected, "{name}");
    }
    assert!(shows(&ctx, &mut app, "Jump Server 4:"));

    choose(&ctx, &mut app, "Session");
    choose(&ctx, &mut app, "xterm-256color");
    assert!(shows(&ctx, &mut app, "vt100"));
    choose(&ctx, &mut app, "vt100");
    window_frame(&ctx, &mut app, vec![press(Key::Escape)]);
    assert!(app.dialog.is_some(), "Escape closed more than the list");
    assert!(shows(&ctx, &mut app, "xterm-256color"));
}

#[test]
fn the_caret_page_offers_every_shape_that_preferences_have() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.cursor = crate::Cursor::Rectangle;
    app.run(&ctx, Command::Connect);
    choose(&ctx, &mut app, "Window");
    assert!(shows(&ctx, &mut app, "rectangle"));
}

#[test]
fn switching_protocols_keeps_each_draft() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    window_frame(&ctx, &mut app, vec![Event::Text("demo@keep.test".into())]);
    choose(&ctx, &mut app, "Shell");
    let Some(Dialog::Server { form, .. }) = &mut app.dialog else {
        panic!("missing draft");
    };
    form.title = "scratch".into();
    form.local_options.wrap = false;
    for tab in ["Telnet", "Tcp", "Serial", "SSH"] {
        choose(&ctx, &mut app, tab);
    }
    let Some(Dialog::Server { form, draft, .. }) = &app.dialog else {
        panic!("missing draft");
    };
    assert_eq!((&*draft.user, &*draft.host), ("demo", "keep.test"));
    assert!(draft.options.terminal.wrap);
    assert_eq!(form.title, "scratch");
    assert!(!form.local_options.wrap);
}

#[test]
fn windows_agent_and_modem_tabs_have_their_own_fields() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    choose(&ctx, &mut app, "Agent");
    choose(&ctx, &mut app, "Windows");
    assert!(shows(&ctx, &mut app, "pageant"));
    assert!(!shows(&ctx, &mut app, "$SSH_AUTH_SOCK"));
    choose(&ctx, &mut app, "X/Y/Z Modem");
    for (tab, command, size) in [
        ("Y Modem", "rb", Some("1024 (YModem-1K)")),
        ("Z Modem", "rz", None),
        ("X Modem", "rx", Some("128 (XModem)")),
    ] {
        choose(&ctx, &mut app, tab);
        assert!(shows(&ctx, &mut app, command));
        assert_eq!(shows(&ctx, &mut app, "Packet size:"), size.is_some());
        assert!(size.is_none_or(|name| shows(&ctx, &mut app, name)));
    }
}

#[test]
fn both_languages_keep_the_footer_reachable_in_a_small_window() {
    for (language, names) in [
        (crate::Language::English, ["Agent", "Cancel", "Connect"]),
        (
            crate::Language::SimplifiedChinese,
            ["身份代理", "取消", "连接"],
        ),
    ] {
        let (ctx, mut app) = opened(Command::Connect, language);
        choose(&ctx, &mut app, names[0]);
        let extent = vec2(650., 440.);
        for _ in 0..4 {
            sized_frame(&ctx, &mut app, extent, vec![]);
        }
        let out = sized_frame(&ctx, &mut app, extent, vec![]);
        let screen = Rect::from_min_size(Pos2::ZERO, extent);
        let [cancel, connect] = [names[1], names[2]].map(|name| {
            let rect = label_rect(&out, name).unwrap_or_else(|| panic!("missing {name}"));
            assert!(screen.contains_rect(rect), "{name} at {rect:?}");
            rect
        });
        assert!(!cancel.intersects(connect));
    }
}

#[test]
fn an_open_list_keeps_the_arrow_keys_and_enter_to_itself() {
    let (ctx, mut app) = opened(Command::Connect, crate::Language::English);
    window_frame(&ctx, &mut app, vec![Event::Text("list.test".into())]);
    // Every row of this list is unavailable.
    choose(&ctx, &mut app, "xterm-256color");
    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        window_frame(&ctx, &mut app, vec![press(key)]);
        window_frame(&ctx, &mut app, vec![]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("stray".into())]);
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("Enter in the list submitted the form");
    };
    assert_eq!((&*draft.host, &*draft.name), ("list.test", ""));
    window_frame(&ctx, &mut app, vec![press(Key::Escape)]);

    choose(&ctx, &mut app, "Proxy");
    choose(&ctx, &mut app, "No proxy");
    for _ in 0..9 {
        window_frame(&ctx, &mut app, vec![press(Key::ArrowDown)]);
    }
    window_frame(&ctx, &mut app, vec![press(Key::Enter)]);
    assert!(shows(&ctx, &mut app, "Jump Server 1:"));
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("missing draft");
    };
    assert!(draft.options.jump_host.is_some());
}

#[test]
fn saved_hosts_offered_as_jump_servers_need_no_other_settings() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    for (host, user, port) in [
        ("plain.test", "", ""),
        ("standard.test", "", "22"),
        ("named.test", "ops", ""),
        ("ported.test", "", "2222"),
    ] {
        app.cfg.servers.push(Server {
            host: host.into(),
            user: user.into(),
            port: port.into(),
            ..Default::default()
        });
    }
    app.run(&ctx, Command::Connect);
    let Some(Dialog::Server { form, .. }) = &app.dialog else {
        panic!("missing form");
    };
    assert_eq!(form.hosts, ["plain.test", "standard.test"]);
}

#[test]
fn every_page_of_every_protocol_fits_the_dialog_in_both_languages() {
    for language in [crate::Language::English, crate::Language::SimplifiedChinese] {
        for command in [Command::Connect, Command::EditDefaults] {
            let (ctx, mut app) = opened(command, language);
            for (tab, pages) in [
                ("Shell", 12),
                ("SSH", 21),
                ("Telnet", 13),
                ("Tcp", 13),
                ("Serial", 12),
            ] {
                choose(&ctx, &mut app, tab);
                choose(&ctx, &mut app, language.pick("Session", "会话"));
                for page in 0..pages {
                    let out = window_frame(&ctx, &mut app, vec![]);
                    for shape in &out.shapes {
                        let egui::Shape::Text(text) = &shape.shape else {
                            continue;
                        };
                        // Text clipped by the page itself, not by its own field.
                        let clip = shape.clip_rect;
                        if clip.width() > 400. && clip.left() > 480. && clip.right() < 895. {
                            let right = text.visual_bounding_rect().right();
                            let label = text.galley.text();
                            assert!(
                                label.is_empty() || right <= clip.right(),
                                "{language:?} {tab} {page}: {label:?}"
                            );
                        }
                    }
                    window_frame(&ctx, &mut app, vec![press(Key::ArrowDown)]);
                    window_frame(&ctx, &mut app, vec![]);
                }
                // The walk went through every page and wrapped to the first.
                let first = language.pick("Charset:", "字符集:(C)");
                assert!(shows(&ctx, &mut app, first), "{language:?} {tab}");
            }
        }
    }
}

#[test]
fn startup_command_delay_and_x11_are_drafts_until_saved() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(dir.path().join("settings.json"));
    app.cfg.servers.push(Server {
        host: "startup.test".into(),
        ..Default::default()
    });
    for commit in [false, true] {
        app.run(&ctx, Command::Edit(0));
        click_label(&ctx, &mut app, "Authentication");
        let frame = window_frame(&ctx, &mut app, vec![]);
        let label = label_rect(&frame, "Execute command after authentication:").unwrap();
        let bottom = label.left_center() + vec2(15., 26.);
        window_click(&ctx, &mut app, bottom);
        window_frame(&ctx, &mut app, vec![Event::Text("pwd".into())]);
        window_click(&ctx, &mut app, label.left_center() + vec2(394., 19.));
        click_label(&ctx, &mut app, "X11");
        click_label(&ctx, &mut app, "External X display");
        click_label(&ctx, &mut app, if commit { "Save" } else { "Cancel" });
        assert!(app.dialog.is_none());
        let argv = app.cfg.servers[0].args(Protocol::Ssh).unwrap();
        assert_eq!(
            argv.iter().any(|v| v.contains("sleep 2\npwd\n")),
            commit,
            "{argv:?}"
        );
        assert_eq!(argv.iter().any(|v| v == "ForwardX11=yes"), commit);
    }
    assert_eq!(
        Settings::read(app.path.as_ref().unwrap()).unwrap().servers,
        app.cfg.servers
    );
}

#[test]
fn logging_controls_persist_only_after_save() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(dir.path().join("settings.json"));
    app.cfg.servers.push(Server {
        host: "output.test".into(),
        ..Default::default()
    });
    for save in [false, true] {
        app.run(&ctx, Command::Edit(0));
        click_label(&ctx, &mut app, "Logging");
        click_label(&ctx, &mut app, "Log printable output");
        click_label(&ctx, &mut app, "Append log file");
        click_label(&ctx, &mut app, if save { "Save" } else { "Cancel" });
        assert!(app.dialog.is_none());
        let value = serde_json::to_value(&app.cfg.servers[0]).unwrap();
        let log = &value["options"]["terminal"]["logging"];
        assert_eq!(log["mode"] == "Printable", save);
        assert_eq!(log["existing"] == "Append", save);
    }
    assert_eq!(
        Settings::read(app.path.as_ref().unwrap()).unwrap().servers,
        app.cfg.servers
    );
    for file in std::fs::read_dir(dir.path()).unwrap() {
        assert!(matches!(
            file.unwrap().file_name().to_str(),
            Some("settings.json" | "settings.lock")
        ));
    }
}

#[test]
fn reference_list_order_and_modem_fields_survive_reopening_without_overriding_ssh() {
    let tmp = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.path = Some(tmp.path().join("settings.json"));
    app.cfg.servers.push(Server {
        host: "options.test".into(),
        ..Default::default()
    });
    let original = app.cfg.servers[0].args(Protocol::Ssh).unwrap();
    app.run(&ctx, Command::Edit(0));
    choose(&ctx, &mut app, "Ciphers");
    let title = in_dialog(&ctx, &mut app, "Ciphers order:").unwrap();
    let first = "aes256-gcm@openssh.com";
    let next = "aes128-gcm@openssh.com";
    let first_y = in_dialog(&ctx, &mut app, first).unwrap().center().y;
    choose(&ctx, &mut app, first);
    window_click(&ctx, &mut app, title.left_center() + vec2(29., 496.));
    assert_eq!(in_dialog(&ctx, &mut app, next).unwrap().center().y, first_y);
    choose(&ctx, &mut app, "X/Y/Z Modem");
    choose(&ctx, &mut app, "Y Modem");
    choose(&ctx, &mut app, "128 (YModem)");
    choose(
        &ctx,
        &mut app,
        "Use this as the default and do not ask again",
    );
    let field = in_dialog(&ctx, &mut app, "rb").unwrap();
    window_click(&ctx, &mut app, field.right_center() + vec2(20., 0.));
    window_frame(
        &ctx,
        &mut app,
        vec![press(Key::End), Event::Text("-custom".into())],
    );
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("expected draft")
    };
    assert_eq!(draft.options.terminal.modem.commands[1], "rb-custom");
    choose(&ctx, &mut app, "X Modem");
    assert!(shows(&ctx, &mut app, "rx"));
    choose(&ctx, &mut app, "Y Modem");
    assert!(shows(&ctx, &mut app, "rb-custom"));
    choose(&ctx, &mut app, "Save");
    assert!(app.dialog.is_none());
    let saved = Settings::read(app.path.as_ref().unwrap()).unwrap();
    assert_eq!(saved.servers[0].args(Protocol::Ssh).unwrap(), original);
    let data = serde_json::to_value(&saved.servers[0]).unwrap();
    let modem = &data["options"]["terminal"]["modem"];
    assert_eq!(modem["remember"], true);
    assert_eq!(modem["use_1k"][1], false);
    assert_eq!(modem["commands"][1], "rb-custom");
    app.run(&ctx, Command::Edit(0));
    choose(&ctx, &mut app, "Ciphers");
    assert_eq!(in_dialog(&ctx, &mut app, next).unwrap().center().y, first_y);
}

#[test]
fn undo_cannot_move_a_cancelled_startup_command_to_another_host() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    for host in ["first.test", "second.test"] {
        app.cfg.servers.push(Server {
            host: host.into(),
            ..Default::default()
        });
    }
    for index in 0..2 {
        app.run(&ctx, Command::Edit(index));
        click_label(&ctx, &mut app, "Authentication");
        let frame = window_frame(&ctx, &mut app, vec![]);
        let label = label_rect(&frame, "Execute command after authentication:").unwrap();
        window_click(&ctx, &mut app, label.left_center() + vec2(15., 26.));
        assert!(TerminalApp::editing(&ctx));
        if index == 0 {
            window_frame(&ctx, &mut app, vec![Event::Text("pwd".into())]);
            for _ in 0..65 {
                window_frame(&ctx, &mut app, vec![]);
            }
        } else {
            undo(&ctx, &mut app);
        }
        let Some(Dialog::Server { draft, .. }) = &app.dialog else {
            panic!("missing draft")
        };
        assert_eq!(
            draft.options.startup_command,
            if index == 0 { "pwd" } else { "" }
        );
        click_label(&ctx, &mut app, "Cancel");
    }
}

#[test]
fn x11_hover_and_right_click_distinguish_inheritance_from_an_explicit_override() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    ctx.style_mut(|s| s.interaction.tooltip_delay = 0.);
    app.run(&ctx, Command::Connect);
    click_label(&ctx, &mut app, "X11");
    let inherited = "Inherited from the system SSH configuration.";
    for (choice, value, hint) in [
        ("", None, inherited),
        (
            "No X display",
            Some(false),
            "X11 forwarding is off for this session.",
        ),
        (
            "External X display",
            Some(true),
            "This session requests untrusted X11 forwarding.",
        ),
        ("reset", None, inherited),
    ] {
        let pos = in_dialog(&ctx, &mut app, "No X display").unwrap().center();
        match choice {
            "" => (),
            "reset" => right_click(&ctx, &mut app, pos),
            _ => click_label(&ctx, &mut app, choice),
        }
        let Some(Dialog::Server { draft, .. }) = &app.dialog else {
            panic!("missing draft")
        };
        assert_eq!(draft.options.forward_x11, value);
        assert_eq!(
            shows(&ctx, &mut app, "Session override"),
            value == Some(false)
        );
        // egui suppresses tooltips immediately after a click.
        for _ in 0..8 {
            window_frame(&ctx, &mut app, vec![]);
        }
        window_frame(
            &ctx,
            &mut app,
            vec![Event::PointerMoved(pos + vec2(6., 0.))],
        );
        for _ in 0..10 {
            window_frame(&ctx, &mut app, vec![]);
        }
        let frame = window_frame(&ctx, &mut app, vec![]);
        assert!(
            frame.shapes.iter().any(|shape| matches!(
                &shape.shape, egui::Shape::Text(t) if t.galley.text().contains(hint)
            )),
            "{hint}"
        );
    }
}

#[test]
fn undo_does_not_share_log_file_names_between_shell_and_ssh() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::Connect);
    for local in [false, true] {
        if local {
            choose(&ctx, &mut app, "Shell");
        }
        choose(&ctx, &mut app, "Logging");
        choose(&ctx, &mut app, "Log printable output");
        let label = in_dialog(&ctx, &mut app, "Log file name:").unwrap();
        window_click(&ctx, &mut app, label.left_center() + vec2(15., 26.));
        assert!(TerminalApp::editing(&ctx));
        if !local {
            window_frame(
                &ctx,
                &mut app,
                vec![press(Key::End), Event::Text(".ssh".into())],
            );
            for _ in 0..65 {
                window_frame(&ctx, &mut app, vec![]);
            }
        } else {
            undo(&ctx, &mut app);
        }
        let Some(Dialog::Server { form, draft, .. }) = &app.dialog else {
            panic!("missing draft")
        };
        assert!(draft.options.terminal.logging.file.ends_with(".ssh"));
        assert_eq!(
            form.local_options.logging.file,
            crate::LogOptions::default().file
        );
    }
}

#[test]
fn compact_session_icon_picker_scrolls_to_the_last_technology_icon() {
    for dark in [true, false] {
        let ctx = Context::default();
        let mut selected = None;
        let anchor = egui::pos2(325., 90.);
        let mut frame = |events| {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(650., 440.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    icons::session::picker(
                        ui,
                        theme::Palette::new(dark),
                        anchor,
                        &mut selected,
                        None,
                    );
                });
            });
        };
        frame(vec![]);
        frame(click_and_type(anchor, vec![]));
        for _ in 0..3 {
            frame(vec![]);
        }
        frame(vec![
            Event::PointerMoved(egui::pos2(325., 220.)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -1400.),
                modifiers: Modifiers::NONE,
            },
        ]);
        for _ in 0..8 {
            frame(vec![]);
        }
        frame(click_and_type(egui::pos2(520., 394.), vec![]));
        assert_eq!(
            selected.unwrap().index(),
            usize::from(crate::SessionIcon::COUNT) - 1
        );
    }
}

#[test]
fn session_icon_search_keeps_enter_local_and_supports_favorites() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.cfg.servers.push(Server {
        host: "example.test".into(),
        ..Default::default()
    });
    app.run(&ctx, Command::Edit(0));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(875., 195.));
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(730., 236.));
    window_frame(&ctx, &mut app, vec![Event::Text("ChatGPT".into())]);
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(matches!(app.dialog, Some(Dialog::Server { .. })));
    assert!(egui::Popup::is_any_open(&ctx));
    let first = egui::pos2(794., 274.);
    right_click(&ctx, &mut app, first);
    click_label(&ctx, &mut app, "Favorites");
    window_click(&ctx, &mut app, first);
    let Some(Dialog::Server { draft, .. }) = &app.dialog else {
        panic!("session editor closed")
    };
    assert_eq!(draft.options.terminal.icon.unwrap().index(), 210);
    assert!(app.cfg.servers[0].options.terminal.icon.is_none());
}
