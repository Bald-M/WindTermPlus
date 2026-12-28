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
    theme::setup(&ctx, crate::Theme::Light);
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
