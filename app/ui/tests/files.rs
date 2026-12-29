use super::*;

#[test]
fn sftp_filer_keeps_english_actions_on_one_line_in_a_narrow_dock() {
    let (ctx, mut app) = desk_without_shell(crate::Language::English);
    app.run(&ctx, Command::New);
    let main = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&main).unwrap().target =
        Target::Remote(Protocol::Sftp, Server::default());
    app.docks.widths[0] = 0.;
    let out = window_frame(&ctx, &mut app, vec![]);
    for label in ["Upload File...", "Download File..."] {
        let text = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(&t.galley),
                _ => None,
            })
            .unwrap();
        assert_eq!(text.rows.len(), 1, "{label}");
        assert!(!text.elided, "{label}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn sftp_drag_opens_the_transfer_form_and_needs_a_separate_enter() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("local file.txt");
    std::fs::write(&file, "sftp ui").unwrap();
    let (ctx, mut app) = desk(
        "/usr/bin/sftp",
        &["-F", "/dev/null", "-D", "/usr/libexec/sftp-server"],
        dir.path().into(),
    );
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().target = Target::Remote(
        Protocol::Sftp,
        Server {
            host: "example.test".into(),
            ..Default::default()
        },
    );
    wait_for_text(&app, "sftp>");
    app.insert_paths(vec![file]);
    let Some(Dialog::Transfer { draft, .. }) = &mut app.dialog else {
        panic!("transfer form missing")
    };
    draft.remote = "uploaded.txt".into();
    activate(&ctx, &mut app, "插入上传命令");
    assert!(app.dialog.is_none());
    wait_for_text(&app, "uploaded.txt");
    let remote = dir.path().join("uploaded.txt");
    assert!(!remote.exists());
    send(&ctx, &mut app, vec![enter()]);
    for _ in 0..200 {
        if std::fs::read_to_string(&remote).as_deref().ok() == Some("sftp ui") {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("upload failed");
}

#[test]
fn disabled_sftp_hides_transfer_actions_and_cannot_create_a_tab() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    let mut server = Server {
        host: "example.test".into(),
        ..Default::default()
    };
    app.desk.panes.get_mut(&main).unwrap().target = Target::Remote(Protocol::Ssh, server.clone());
    let enabled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&enabled, "打开 SFTP").is_some());
    server.options.sftp = false;
    app.cfg.servers.push(server.clone());
    app.desk.panes.get_mut(&main).unwrap().target = Target::Remote(Protocol::Ssh, server);
    let disabled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&disabled, "打开 SFTP").is_none());
    let n = app.desk.tabs.len();
    app.run(&ctx, Command::Sftp);
    app.run(&ctx, Command::Saved(0, Protocol::Sftp));
    assert_eq!(app.desk.tabs.len(), n);
    assert_eq!(app.desk.active_id(), Some(main));
}

#[test]
fn file_manager_transfers_follow_the_main_session_even_when_dock_has_focus() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.desk.panes.get_mut(&main).unwrap().target =
        Target::Remote(Protocol::Sftp, Server::default());
    app.run(&ctx, Command::Focus(dock));
    let out = window_frame(&ctx, &mut app, vec![]);
    let pos = label_rect(&out, "上传文件…").unwrap().center();
    window_click(&ctx, &mut app, pos);
    assert!(matches!(app.dialog, Some(Dialog::Transfer { id, .. }) if id == main));
}

#[test]
fn a_path_draft_does_not_follow_the_focus_into_another_pane() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ctx, mut app) = desk("/bin/cat", &[], first.path().into());
    open_main_with_cat(&ctx, &mut app, first.path());
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(86., 289.));
    window_frame(&ctx, &mut app, vec![Event::Text("draft".into())]);
    let edited = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&edited, "draft").is_some());
    // Commands such as Next Pane leave the keyboard focus in the field.
    open_main_with_cat(&ctx, &mut app, second.path());
    let moved = window_frame(&ctx, &mut app, vec![]);
    let path = format!("{}{}", second.path().display(), std::path::MAIN_SEPARATOR);
    assert!(label_rect(&moved, "draft").is_none());
    assert!(label_rect(&moved, &path).is_some());
}

#[test]
fn clearing_the_filer_path_only_edits_the_field_until_enter() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("untouched"), "content").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    for _ in 0..4 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(86., 289.));
    window_frame(&ctx, &mut app, vec![Event::Text("draft".into())]);
    let edited = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&edited, "draft").is_some());
    assert!(label_rect(&edited, "untouched").is_some());
    assert!(!app.active().unwrap().text().contains("draft"));
    window_click(&ctx, &mut app, egui::pos2(510., 200.));
    let cancelled = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&cancelled, "draft").is_none());
    let path = format!("{}{}", dir.path().display(), std::path::MAIN_SEPARATOR);
    assert!(label_rect(&cancelled, &path).is_some());
    assert!(label_rect(&cancelled, "untouched").is_some());
}

#[test]
fn hidden_files_stay_visible_after_closing_and_reopening_the_main_shell() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(".hidden"), "test").unwrap();
    std::fs::write(dir.path().join("visible"), "test").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let mut next = app.cfg.clone();
    next.interface.hidden_files = true;
    app.save(&ctx, next).unwrap();
    for _ in 0..2 {
        let main = open_main_with_cat(&ctx, &mut app, dir.path());
        let until = Instant::now() + Duration::from_secs(5);
        let mut frame = window_frame(&ctx, &mut app, vec![]);
        while label_rect(&frame, "visible").is_none() && Instant::now() < until {
            frame = window_frame(&ctx, &mut app, vec![]);
        }
        assert!(label_rect(&frame, ".hidden").is_some());
        app.close(&ctx, main, true);
        assert!(app.desk.current(Group::Main).is_none());
        window_frame(&ctx, &mut app, vec![]);
    }
}

#[test]
fn file_manager_sorts_on_the_header_and_inserts_a_quoted_path_in_the_main_pane() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("alpha"), "first").unwrap();
    std::fs::write(dir.path().join("zeta name"), "last").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::Focus(dock));
    let mut frame = window_frame(&ctx, &mut app, vec![]);
    let deadline = Instant::now() + Duration::from_secs(4);
    while label_rect(&frame, "alpha").is_none() && Instant::now() < deadline {
        std::thread::yield_now();
        frame = window_frame(&ctx, &mut app, vec![]);
    }
    let before = label_rect(&frame, "alpha").expect("file entries");
    assert!(before.top() < label_rect(&frame, "zeta name").unwrap().top());
    let header = label_rect(&frame, "名称").unwrap();
    window_click(&ctx, &mut app, header.center());
    let sorted = window_frame(&ctx, &mut app, vec![]);
    let file = label_rect(&sorted, "zeta name").expect("wide filename column");
    assert!(file.top() < label_rect(&sorted, "alpha").unwrap().top());
    for _ in 0..2 {
        window_click(&ctx, &mut app, file.center());
    }
    assert_eq!(app.desk.active_id(), Some(main));
    wait_for_text(&app, "zeta name'");
    assert!(
        !app.desk.panes[&dock]
            .session
            .as_ref()
            .unwrap()
            .text()
            .contains("zeta")
    );
}

#[test]
fn the_filer_heading_footer_and_empty_space_share_a_menu() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("alpha"), "first").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    let mut frame = window_frame(&ctx, &mut app, vec![]);
    let deadline = Instant::now() + Duration::from_secs(4);
    while label_rect(&frame, "alpha").is_none() && Instant::now() < deadline {
        std::thread::yield_now();
        frame = window_frame(&ctx, &mut app, vec![]);
    }
    let file = label_rect(&frame, "alpha").expect("file entries").center();
    let heading = label_rect(&frame, "名称").unwrap().center();
    let empty = file + egui::vec2(0., 48.);
    let footer = egui::pos2(file.x, 451.);
    let mut escape = enter();
    if let Event::Key { key, .. } = &mut escape {
        *key = Key::Escape;
    }
    for spot in [heading, empty, footer] {
        assert!(label_rect(&frame, "复制目录路径").is_none());
        right_click(&ctx, &mut app, spot);
        let open = window_frame(&ctx, &mut app, vec![]);
        assert!(label_rect(&open, "复制目录路径").is_some(), "{spot:?}");
        window_frame(&ctx, &mut app, vec![escape.clone()]);
        frame = window_frame(&ctx, &mut app, vec![]);
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_lists_remote_home_over_the_authenticated_session() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    std::fs::create_dir_all(home.join("folder one")).unwrap();
    std::fs::write(home.join("folder one/inside"), "").unwrap();
    std::fs::write(home.join("sample.txt"), "abc").unwrap();
    std::fs::write(home.join(".hidden"), "").unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    let operation = format!(
        "if test -t 0; then exec /bin/cat; else exec /usr/libexec/sftp-server -d '{}'; fi",
        home.display()
    );
    let (session, mut daemon, server) =
        crate::session::openssh_tests::connect(dir.path(), Protocol::Ssh, true, &operation, &ctx);
    let pane = app.desk.panes.get_mut(&main).unwrap();
    pane.target = Target::Remote(Protocol::Ssh, server);
    pane.session = Ok(session);
    let tabs = app.desk.tabs.len();
    let wait = |app: &mut TerminalApp, label: &str| {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let frame = window_frame(&ctx, app, vec![]);
            if label_rect(&frame, label).is_some() {
                break frame;
            }
            assert!(Instant::now() < deadline, "missing remote entry {label}");
            std::thread::sleep(Duration::from_millis(15));
        }
    };
    let frame = wait(&mut app, "sample.txt");
    assert!(label_rect(&frame, ".hidden").is_none());
    assert!(label_rect(&frame, "打开 SFTP").is_none());
    app.cfg.theme = crate::Theme::Light;
    app.run(&ctx, Command::ToggleHiddenFiles);
    let frame = wait(&mut app, ".hidden");
    let folder = label_rect(&frame, "folder one").unwrap().center();
    for _ in 0..2 {
        window_click(&ctx, &mut app, folder);
    }
    let frame = wait(&mut app, "inside");
    assert!(label_rect(&frame, "sample.txt").is_none());
    let _ = daemon.kill();
    let _ = daemon.wait();
    assert_eq!(app.desk.tabs.len(), tabs);
}
