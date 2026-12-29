use super::*;

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        modifiers,
        physical_key: None,
        pressed: true,
        repeat: false,
    }
}

fn click_label(ctx: &Context, app: &mut TerminalApp, label: &str) {
    for _ in 0..3 {
        window_frame(ctx, app, vec![]);
    }
    let output = window_frame(ctx, app, vec![]);
    let pos = label_rect(&output, label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .center();
    window_click(ctx, app, pos);
}

#[test]
fn local_edit_sends_only_the_final_line_and_escape_returns_to_the_pty() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "while read -r line; do echo GOT:$line; done"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Paste("draft".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "draft").is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::A, Modifiers::COMMAND),
            Event::Text("已修改".into()),
            enter(),
        ],
    );
    wait_for_text(&app, "GOT:已修改");
    assert!(TerminalApp::editing(&ctx));
    assert!(!app.active().unwrap().text().contains("draft"));
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    window_frame(&ctx, &mut app, vec![Event::Text("direct".into()), enter()]);
    wait_for_text(&app, "GOT:direct");
    click_label(&ctx, &mut app, "历史");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "已修改").is_some());
    assert!(label_rect(&out, "direct").is_none());
}

#[test]
fn multiline_edits_require_review_and_cancel_preserves_the_draft() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read a; read b; echo BOTH:$a:$b"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![
            Event::Text("one".into()),
            key(Key::Enter, Modifiers::SHIFT),
            Event::Text("two".into()),
        ],
    );
    assert!(app.dialog.is_none());
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(app.dialog.is_some());
    assert!(!app.active().unwrap().text().contains("one"));
    click_label(&ctx, &mut app, "取消");
    click_label(&ctx, &mut app, "执行");
    activate(&ctx, &mut app, "确认执行");
    wait_for_text(&app, "BOTH:one:two");
}

#[test]
fn paste_preference_redirects_only_terminal_paste_and_reveals_a_hidden_bar() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "选项");
    click_label(&ctx, &mut app, "终端粘贴先进入输入框");
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    window_click(&ctx, &mut app, egui::pos2(1050., 72.));
    window_frame(&ctx, &mut app, vec![Event::Paste("filter".into())]);
    assert_eq!(app.docks.filters[docks::Panel::Sessions as usize], "filter");
    window_click(&ctx, &mut app, egui::pos2(420., 600.));
    app.run(&ctx, Command::ToggleQuick);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![Event::Paste("pending".into())]);
    window_frame(&ctx, &mut app, vec![Event::Text("!".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "pending!").is_some());
    assert!(!app.active().unwrap().text().contains("pending"));
    window_frame(&ctx, &mut app, vec![enter()]);
    wait_for_text(&app, "pending!");
}

#[test]
fn recall_down_restores_original_draft_and_history_click_never_executes() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read a; echo FIRST:$a; read b; echo NEXT:$b"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("first".into()), enter()]);
    wait_for_text(&app, "FIRST:first");
    window_frame(&ctx, &mut app, vec![Event::Text("unfinished".into())]);
    window_frame(&ctx, &mut app, vec![key(Key::ArrowUp, Modifiers::NONE)]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "first").is_some());
    window_frame(&ctx, &mut app, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "unfinished").is_some());
    click_label(&ctx, &mut app, "历史");
    click_label(&ctx, &mut app, "first");
    window_frame(&ctx, &mut app, vec![Event::Text("-edited".into()), enter()]);
    wait_for_text(&app, "NEXT:first-edited");
}

#[test]
fn switching_targets_and_disconnect_keep_unsent_commands_local() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let dock = app.desk.active_id().unwrap();
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Paste("draft-A".into())]);
    let main = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Paste("draft-B".into())]);
    app.run(&ctx, Command::Focus(dock));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "draft-A").is_some());
    assert!(label_rect(&out, "draft-B").is_none());
    app.run(&ctx, Command::Focus(main));
    app.desk
        .panes
        .get_mut(&main)
        .unwrap()
        .session
        .as_mut()
        .unwrap()
        .disconnect();
    click_label(&ctx, &mut app, "执行");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "draft-B").is_some());
    assert!(app.dialog.is_none());
    app.run(&ctx, Command::Focus(dock));
    assert!(!app.active().unwrap().text().contains("draft"));
}

#[test]
fn on_disk_history_is_opt_in_and_never_backfills_memory_or_private_commands() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let file = dir.path().join("command-history.json");
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    app.path = Some(path.clone());
    app.cfg.save(&path).unwrap();
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("memory-only".into()), enter()],
    );
    wait_for_text(&app, "memory-only");
    assert!(!file.exists());
    click_label(&ctx, &mut app, "选项");
    click_label(&ctx, &mut app, "保存到本机（明文）");
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("persistent".into()), enter()],
    );
    click_label(&ctx, &mut app, "选项");
    click_label(&ctx, &mut app, "隐私模式（不记录新命令）");
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("private-only".into()), enter()],
    );
    wait_for_text(&app, "private-only");
    let json = std::fs::read_to_string(&file).unwrap();
    assert!(json.contains("persistent"));
    assert!(!json.contains("memory-only") && !json.contains("private-only"));
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("persistent")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o077,
            0
        );
    }
    let ctx = Context::default();
    let mut reopened = TerminalApp::start(&ctx, Settings::read(&path).unwrap(), Some(path));
    click_label(&ctx, &mut reopened, "历史");
    let out = window_frame(&ctx, &mut reopened, vec![]);
    assert!(label_rect(&out, "persistent").is_some());
    assert!(label_rect(&out, "private-only").is_none());
    click_label(&ctx, &mut reopened, "清空当前历史");
    assert!(
        !std::fs::read_to_string(&file)
            .unwrap()
            .contains("persistent")
    );
}

#[test]
fn changing_paste_routing_preserves_other_windows_settings_and_unknown_profile_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    app.path = Some(path.clone());
    // Another window saved a newer profile after this window started.
    let mut expected = serde_json::json!({
        "interface": {"style": "compact"},
        "servers": [{"host":"test.invalid", "options":{"label":"other"}}],
        "private_commands": true
    });
    std::fs::write(&path, expected.to_string()).unwrap();
    click_label(&ctx, &mut app, "选项");
    click_label(&ctx, &mut app, "终端粘贴先进入输入框");
    expected["paste_to_command_bar"] = true.into();
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, expected);
    assert!(app.cfg.paste_to_command_bar);
    std::fs::write(&path, "{invalid").unwrap();
    click_label(&ctx, &mut app, "终端粘贴先进入输入框");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{invalid");
    assert!(app.cfg.paste_to_command_bar);
    std::fs::remove_file(&path).unwrap();
    app.cfg.servers.push(Server {
        host: "deleted.invalid".into(),
        ..Server::default()
    });
    click_label(&ctx, &mut app, "终端粘贴先进入输入框");
    let updated = Settings::read(&path).unwrap();
    assert!(updated.servers.is_empty());
    assert!(!updated.paste_to_command_bar && !app.cfg.paste_to_command_bar);
}

#[test]
fn cancel_returns_to_local_edits_and_large_pastes_still_need_review() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    let large = "a".repeat(4097);
    window_frame(&ctx, &mut app, vec![Event::Paste(large.clone())]);
    assert!(app.dialog.is_none());
    window_frame(&ctx, &mut app, vec![enter()]);
    click_label(&ctx, &mut app, "取消");
    assert!(TerminalApp::editing(&ctx));
    window_frame(&ctx, &mut app, vec![Event::Text("suffix".into()), enter()]);
    assert!(
        matches!(app.dialog, Some(Dialog::Execute { ref text, .. }) if text == &(large + "suffix"))
    );
    assert!(!app.active().unwrap().text().contains("suffix"));
}

#[test]
fn ime_acceptance_cannot_submit_a_command() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read t; echo GOT:$t"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![
            Event::Ime(ImeEvent::Enabled),
            Event::Ime(ImeEvent::Preedit("ni".into())),
        ],
    );
    window_frame(
        &ctx,
        &mut app,
        vec![
            enter(),
            Event::Ime(ImeEvent::Commit("你好".into())),
            Event::Ime(ImeEvent::Disabled),
        ],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "你好").is_some());
    window_frame(&ctx, &mut app, vec![Event::Text("!".into()), enter()]);
    wait_for_text(&app, "GOT:你好!");
}

#[test]
fn confirmation_cannot_be_redirected_to_a_different_pane() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Paste("unsafe\nsecond".into()), enter()],
    );
    app.run(&ctx, Command::Focus(dock));
    activate(&ctx, &mut app, "确认执行");
    assert!(!app.active().unwrap().text().contains("unsafe"));
    app.run(&ctx, Command::Focus(main));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "unsafe\nsecond").is_some());
    assert!(!app.active().unwrap().text().contains("unsafe"));
}

#[test]
fn search_filters_history_without_editing_the_draft_and_removal_is_scoped() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    for text in ["alpha", "beta", "alpha"] {
        window_frame(&ctx, &mut app, vec![Event::Text(text.into()), enter()]);
    }
    window_frame(&ctx, &mut app, vec![Event::Text("keep".into())]);
    click_label(&ctx, &mut app, "历史");
    let out = window_frame(&ctx, &mut app, vec![]);
    let a = label_rect(&out, "alpha").unwrap();
    let b = label_rect(&out, "beta").unwrap();
    assert!(a.top() < b.top());
    assert!(
        (a.left() - b.left()).abs() < 2.,
        "history should align at the start of each command {a:?} {b:?}"
    );
    window_frame(&ctx, &mut app, vec![Event::Text("BET".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "alpha").is_none());
    assert!(label_rect(&out, "beta").is_some());
    click_label(&ctx, &mut app, "×");
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    click_label(&ctx, &mut app, "历史");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "keep").is_some());
    assert!(label_rect(&out, "alpha").is_some());
    assert!(label_rect(&out, "beta").is_none());
}

#[test]
fn command_editor_takes_focus_from_terminal_search() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read t; echo GOT:$t"],
        std::env::temp_dir(),
    );
    app.run(&ctx, Command::Find);
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("edit".into()), enter()]);
    assert!(app.find.is_none());
    wait_for_text(&app, "GOT:edit");
}

#[test]
fn line_breaks_are_visible_before_confirmation_and_controls_are_never_sent() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Paste("a\rb\r\nc".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "a\nb\nc").is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::A, Modifiers::COMMAND),
            Event::Paste("unsafe\x1b[201~".into()),
            enter(),
        ],
    );
    assert!(app.dialog.is_none());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::A, Modifiers::COMMAND),
            Event::Text("safe-end".into()),
            enter(),
        ],
    );
    wait_for_text(&app, "safe-end");
    assert!(!app.active().unwrap().text().contains("unsafe"));
}

#[test]
fn execute_keeps_enter_outside_the_bracketed_paste() {
    // Inspect bytes on a raw PTY. Paste 'ab' between the two six-byte markers, then CR.
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            r#"stty raw -echo; printf '\033[?2004hREADY'; dd bs=1 count=15 2>/dev/null | od -An -tx1 | tr -d ' '"#,
        ],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "READY");
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("ab".into()), enter()]);
    wait_for_text(&app, "1b5b3230307e61621b5b3230317e0d");
}

#[test]
fn keyboard_tab_switch_keeps_editing_local_without_submitting_another_draft() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let first = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("first".into())]);
    let second = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("second".into())]);
    window_frame(
        &ctx,
        &mut app,
        vec![key(Key::Tab, Modifiers::CTRL), enter()],
    );
    assert_eq!(app.desk.active_id(), Some(first));
    window_frame(&ctx, &mut app, vec![Event::Text("!".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "first!").is_some());
    assert!(!app.active().unwrap().text().contains("first"));
    window_frame(&ctx, &mut app, vec![key(Key::Num2, Modifiers::MAC_CMD)]);
    assert_eq!(app.desk.active_id(), Some(second));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "second").is_some());
    assert!(!app.active().unwrap().text().contains("second"));
}

#[test]
fn enter_before_a_batched_paste_cannot_submit_unseen_text() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![enter(), Event::Paste("pending".into())],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "pending").is_some());
    assert!(!app.active().unwrap().text().contains("pending"));
}

#[test]
fn review_identifies_the_actual_destination_even_for_duplicate_display_names() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(
        Protocol::Ssh,
        Server {
            name: "开发环境".into(),
            host: "dev.example.test".into(),
            user: "demo".into(),
            port: "2222".into(),
            ..Server::default()
        },
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Paste("echo one\necho two".into()), enter()],
    );
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(out.shapes.iter().any(|shape|
        matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text().contains("demo@dev.example.test:2222")
            && t.visual_bounding_rect().top() < 600.)));
}

#[test]
fn enter_before_history_navigation_cannot_execute_recalled_text() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read a; echo FIRST:$a; read b; echo NEXT:$b"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(
        &ctx,
        &mut app,
        vec![Event::Text("previous".into()), enter()],
    );
    wait_for_text(&app, "FIRST:previous");
    window_frame(&ctx, &mut app, vec![Event::Text("draft".into())]);
    for (arrow, expected) in [(Key::ArrowUp, "previous"), (Key::ArrowDown, "draft")] {
        window_frame(&ctx, &mut app, vec![enter(), key(arrow, Modifiers::NONE)]);
        let out = window_frame(&ctx, &mut app, vec![]);
        assert!(
            label_rect(&out, expected).is_some(),
            "{expected} must stay local"
        );
    }
    window_frame(&ctx, &mut app, vec![Event::Text("!".into()), enter()]);
    wait_for_text(&app, "NEXT:draft!");
}

#[cfg(target_os = "macos")]
#[test]
fn native_next_pane_preserves_local_editing_during_a_split_switch() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let dock = app.desk.active_id().unwrap();
    app.run(&ctx, Command::Split(Axis::Across));
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("other-pane".into())]);
    app.dispatch_menu(&ctx, Command::NextPane);
    window_frame(&ctx, &mut app, vec![enter()]);
    assert_eq!(app.desk.active_id(), Some(dock));
    window_frame(&ctx, &mut app, vec![Event::Paste("unsent".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "unsent").is_some());
    assert!(!app.active().unwrap().text().contains("unsent"));
}

#[test]
fn repeated_history_keys_in_one_frame_recall_in_order() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    click_label(&ctx, &mut app, "输入命令，回车执行");
    for text in ["first", "second"] {
        window_frame(&ctx, &mut app, vec![Event::Text(text.into()), enter()]);
    }
    window_frame(&ctx, &mut app, vec![key(Key::ArrowUp, Modifiers::NONE); 2]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "first").is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::ArrowDown, Modifiers::NONE),
            key(Key::ArrowUp, Modifiers::NONE),
        ],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "first").is_some());
}

#[test]
fn history_navigation_cannot_prepend_an_old_command_to_a_batched_paste() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read a; echo FIRST:$a; read b; echo NEXT:$b"],
        std::env::temp_dir(),
    );
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("old".into()), enter()]);
    wait_for_text(&app, "FIRST:old");
    window_frame(
        &ctx,
        &mut app,
        vec![
            Event::Paste("pending".into()),
            key(Key::ArrowUp, Modifiers::NONE),
            enter(),
        ],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "pending").is_some());
    assert!(TerminalApp::editing(&ctx));
    window_frame(&ctx, &mut app, vec![enter()]);
    wait_for_text(&app, "NEXT:pending");
}

#[test]
fn closing_a_tab_drops_private_drafts_and_undo_states() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.private_commands = true;
    app.run(&ctx, Command::New);
    let left = app.desk.active_id().unwrap();
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("draft-one".into())]);
    app.run(&ctx, Command::Split(Axis::Across));
    let right = app.desk.active_id().unwrap();
    click_label(&ctx, &mut app, "输入命令，回车执行");
    window_frame(&ctx, &mut app, vec![Event::Text("draft-two".into())]);
    for id in [left, right] {
        assert!(egui::TextEdit::load_state(&ctx, crate::ui::command_bar::editor_id(id)).is_some());
    }
    app.run(&ctx, Command::CloseTab);
    for id in [left, right] {
        assert!(!app.desk.panes.contains_key(&id));
        assert!(egui::TextEdit::load_state(&ctx, crate::ui::command_bar::editor_id(id)).is_none());
    }
}

#[test]
fn focus_shortcut_and_immediate_paste_are_local_even_with_hidden_bar() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "read t; echo GOT:$t"],
        std::env::temp_dir(),
    );
    app.run(&ctx, Command::ToggleQuick);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::L, Modifiers::MAC_CMD | Modifiers::ALT),
            Event::Paste("pending".into()),
        ],
    );
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "pending").is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::A, Modifiers::COMMAND),
            Event::Text("edited".into()),
            enter(),
        ],
    );
    wait_for_text(&app, "GOT:edited");
    assert!(!app.active().unwrap().text().contains("pending"));
}

#[test]
fn focus_shortcut_takes_an_immediate_paste_from_search() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    window_frame(&ctx, &mut app, vec![key(Key::F, Modifiers::MAC_CMD)]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.find.is_some());
    window_frame(
        &ctx,
        &mut app,
        vec![
            key(Key::L, Modifiers::MAC_CMD | Modifiers::ALT),
            Event::Paste("local".into()),
        ],
    );
    assert!(app.find.is_none());
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "local").is_some());
    assert!(!app.active().unwrap().text().contains("local"));
}

#[cfg(target_os = "macos")]
fn native_frame(ctx: &Context, app: &mut TerminalApp, command: Command, events: Vec<Event>) {
    use eframe::App;
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1160., 740.))),
        events,
        ..Default::default()
    };
    app.keyboard_with_menu(ctx, &mut raw, &[command]);
    let _ = ctx.run(raw, |ctx| {
        app.update(ctx, &mut eframe::Frame::_new_kittest())
    });
}

#[cfg(target_os = "macos")]
#[test]
fn native_find_claims_immediate_input_from_terminal_and_command_bar() {
    for editing in [false, true] {
        let (ctx, mut app) = desk(
            "/bin/sh",
            &["-c", "read a; echo FIRST:$a"],
            std::env::temp_dir(),
        );
        window_frame(&ctx, &mut app, vec![]);
        if editing {
            app.edit_command(&ctx, None);
            window_frame(&ctx, &mut app, vec![Event::Text("draft".into())]);
        }
        native_frame(
            &ctx,
            &mut app,
            Command::Find,
            vec![Event::Paste("search-only".into()), enter()],
        );
        assert_eq!(app.find.as_ref().unwrap().query, "search-only");
        window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
        if editing {
            let out = window_frame(&ctx, &mut app, vec![]);
            assert!(label_rect(&out, "draft").is_some());
        }
        window_frame(&ctx, &mut app, vec![Event::Text("marker".into()), enter()]);
        wait_for_text(&app, "FIRST:marker");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn native_forms_never_forward_same_frame_paste_to_the_terminal() {
    for command in [Command::Connect, Command::Settings] {
        let (ctx, mut app) = desk(
            "/bin/sh",
            &["-c", "read a; echo FIRST:$a"],
            std::env::temp_dir(),
        );
        window_frame(&ctx, &mut app, vec![]);
        native_frame(
            &ctx,
            &mut app,
            command,
            vec![Event::Paste("form-only".into()), enter()],
        );
        assert!(app.dialog.is_some());
        app.dialog = None;
        app.input(b"marker\r".to_vec());
        wait_for_text(&app, "FIRST:marker");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn native_switch_cannot_redirect_a_batched_paste_to_the_other_pty() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let first = app.desk.active_id().unwrap();
    app.run(&ctx, Command::Split(Axis::Across));
    let second = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&second).unwrap().session = Session::spawn(
        Launch {
            env: Vec::new(),
            profile: Default::default(),
            program: "/bin/cat".into(),
            args: vec![],
            cwd: std::env::temp_dir(),
        },
        size(100, 24),
        &app.cfg,
        &ctx,
    );
    let switch = |app: &mut TerminalApp, events| {
        native_frame(&ctx, app, Command::NextPane, events);
    };
    window_frame(&ctx, &mut app, vec![]);
    switch(
        &mut app,
        vec![
            key(Key::L, Modifiers::MAC_CMD | Modifiers::ALT),
            Event::Paste("draft-second".into()),
            enter(),
        ],
    );
    assert_eq!(app.desk.active_id(), Some(first));
    assert!(TerminalApp::editing(&ctx));
    window_frame(&ctx, &mut app, vec![key(Key::Escape, Modifiers::NONE)]);
    switch(&mut app, vec![Event::Paste("direct-first".into()), enter()]);
    assert_eq!(app.desk.active_id(), Some(second));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "draft-second").is_some());
    window_frame(&ctx, &mut app, vec![Event::Text("marker".into()), enter()]);
    wait_for_text(&app, "marker");
    assert!(!app.active().unwrap().text().contains("direct-first"));
    assert!(!app.active().unwrap().text().contains("draft-second"));
    app.run(&ctx, Command::Focus(first));
    wait_for_text(&app, "direct-first");
    assert!(!app.active().unwrap().text().contains("draft-second"));
}

#[cfg(target_os = "macos")]
#[test]
fn native_split_duplicates_the_session_whose_menu_is_open() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.servers.push(Server {
        host: "saved.invalid".into(),
        ..Server::default()
    });
    window_frame(&ctx, &mut app, vec![]);
    let panes = app.desk.panes.len();
    let split = Command::Split(Axis::Across);
    egui::Popup::open_id(&ctx, egui::Id::new(("saved-session", 0_usize)));
    native_frame(
        &ctx,
        &mut app,
        split,
        vec![Event::Paste("form-only".into()), enter()],
    );
    assert!(app.dialog.is_some());
    assert_eq!(app.desk.panes.len(), panes);
    app.dialog = None;
    app.input(b"marker\r".to_vec());
    wait_for_text(&app, "marker");
    assert!(!app.active().unwrap().text().contains("form-only"));
    native_frame(&ctx, &mut app, split, vec![]);
    assert!(app.dialog.is_none());
    assert_eq!(app.desk.panes.len(), panes + 1);
}
