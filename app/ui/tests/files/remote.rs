use super::*;
use std::{fs, path::Path, process::Child};

fn connect(dir: &Path, home: &Path) -> (Context, TerminalApp, Child) {
    let (ctx, mut app) = desk("/bin/cat", &[], dir.into());
    let main = open_main_with_cat(&ctx, &mut app, dir);
    let operation = format!(
        "if test -t 0; then exec /bin/cat; else exec /usr/libexec/sftp-server -d '{}'; fi",
        home.display()
    );
    let (session, daemon, server) =
        crate::session::openssh_tests::connect(dir, Protocol::Ssh, true, &operation, &ctx);
    let pane = app.desk.panes.get_mut(&main).unwrap();
    pane.target = Target::Remote(Protocol::Ssh, server);
    pane.session = Ok(session);
    (ctx, app, daemon)
}

fn wait(ctx: &Context, app: &mut TerminalApp, label: &str) -> egui::FullOutput {
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        let frame = window_frame(ctx, app, vec![]);
        if label_rect(&frame, label).is_some() {
            return frame;
        }
        assert!(Instant::now() < deadline, "missing {label}");
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn location(ctx: &Context, app: &mut TerminalApp, label: &str) -> Pos2 {
    label_rect(&wait(ctx, app, label), label).unwrap().center()
}

fn press(ctx: &Context, app: &mut TerminalApp, key: Key, modifiers: Modifiers) {
    window_frame(
        ctx,
        app,
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
    );
}

fn type_text(ctx: &Context, app: &mut TerminalApp, text: impl Into<String>) {
    window_frame(ctx, app, vec![Event::Text(text.into())]);
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_lists_remote_home_over_the_authenticated_session() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    fs::create_dir_all(home.join("folder one")).unwrap();
    fs::write(home.join("folder one/inside"), "").unwrap();
    fs::write(home.join("sample.txt"), "abc").unwrap();
    fs::write(home.join(".hidden"), "").unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    let tabs = app.desk.tabs.len();
    let frame = wait(&ctx, &mut app, "sample.txt");
    assert!(label_rect(&frame, ".hidden").is_none());
    assert!(label_rect(&frame, "打开 SFTP").is_none());
    app.cfg.theme = crate::Theme::Light;
    app.run(&ctx, Command::ToggleHiddenFiles);
    let frame = wait(&ctx, &mut app, ".hidden");
    let folder = label_rect(&frame, "folder one").unwrap().center();
    for _ in 0..2 {
        window_click(&ctx, &mut app, folder);
    }
    let frame = wait(&ctx, &mut app, "inside");
    assert!(label_rect(&frame, "sample.txt").is_none());
    let _ = daemon.kill();
    let _ = daemon.wait();
    assert_eq!(app.desk.tabs.len(), tabs);
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_commands_use_the_selected_entry_and_never_type_into_the_shell() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    fs::create_dir(&home).unwrap();
    fs::write(home.join("sample.txt"), "abc").unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    let sample = location(&ctx, &mut app, "sample.txt");
    let empty = sample + vec2(0., 65.);
    window_click(&ctx, &mut app, empty);
    press(&ctx, &mut app, Key::Delete, Modifiers::NONE);
    assert!(app.dialog.is_none());
    let cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;
    press(&ctx, &mut app, Key::N, cmd);
    wait(&ctx, &mut app, "新建文件");
    type_text(&ctx, &mut app, "new file");
    click_label(&ctx, &mut app, "创建");
    let new = location(&ctx, &mut app, "new file");
    assert_eq!(fs::read(home.join("new file")).unwrap(), b"");
    window_click(&ctx, &mut app, new);
    press(&ctx, &mut app, Key::F2, Modifiers::NONE);
    wait(&ctx, &mut app, "重命名");
    type_text(&ctx, &mut app, "renamed");
    click_label(&ctx, &mut app, "确定");
    let renamed = location(&ctx, &mut app, "renamed");
    assert!(!home.join("new file").exists());
    right_click(&ctx, &mut app, renamed);
    click_label(&ctx, &mut app, "属性…");
    wait(&ctx, &mut app, "UID / GID");
    let properties = window_frame(&ctx, &mut app, vec![]);
    for label in [
        "0 字节",
        &home
            .canonicalize()
            .unwrap()
            .join("renamed")
            .display()
            .to_string(),
    ] {
        assert!(
            properties
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, egui::Shape::Text(t)
            if t.galley.text() == label && !t.galley.elided)),
            "truncated property {label}"
        );
    }
    click_label(&ctx, &mut app, "关闭");
    assert!(app.dialog.is_none());
    press(&ctx, &mut app, Key::Delete, Modifiers::NONE);
    assert!(app.dialog.is_some());
    wait(&ctx, &mut app, "删除");
    click_label(&ctx, &mut app, "取消");
    assert!(home.join("renamed").exists());
    right_click(&ctx, &mut app, renamed);
    click_label(&ctx, &mut app, "删除");
    click_label(&ctx, &mut app, "确认删除");
    let deadline = Instant::now() + Duration::from_secs(6);
    while home.join("renamed").exists() {
        window_frame(&ctx, &mut app, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(fs::read(home.join("sample.txt")).unwrap(), b"abc");
    assert!(!app.active().unwrap().text().contains("renamed"));
    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_shortcuts_transfer_in_the_current_directory_and_move_and_link_items() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    let downloads = dir.path().join("downloads");
    let source = dir.path().join("one two");
    fs::create_dir(&home).unwrap();
    fs::create_dir(&downloads).unwrap();
    fs::write(&source, b"binary\0\xff").unwrap();
    fs::write(home.join("sample"), "").unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    app.cfg.theme = crate::Theme::Light;
    let empty = location(&ctx, &mut app, "sample") + vec2(0., 72.);
    window_click(&ctx, &mut app, empty);
    press(&ctx, &mut app, Key::Enter, Modifiers::ALT);
    wait(&ctx, &mut app, "UID / GID");
    click_label(&ctx, &mut app, "关闭");
    press(&ctx, &mut app, Key::F4, Modifiers::NONE);
    wait(&ctx, &mut app, "上传到当前目录");
    type_text(&ctx, &mut app, source.to_str().unwrap());
    click_label(&ctx, &mut app, "上传");
    let uploaded = location(&ctx, &mut app, "one two");
    assert_eq!(fs::read(home.join("one two")).unwrap(), b"binary\0\xff");
    window_click(&ctx, &mut app, uploaded);
    press(&ctx, &mut app, Key::F3, Modifiers::NONE);
    wait(&ctx, &mut app, "本地保存目录");
    type_text(&ctx, &mut app, downloads.to_str().unwrap());
    click_label(&ctx, &mut app, "保存");
    let deadline = Instant::now() + Duration::from_secs(6);
    while app.file_job.is_some() {
        window_frame(&ctx, &mut app, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        fs::read(downloads.join("one two")).unwrap(),
        b"binary\0\xff"
    );
    let cmd = Modifiers::MAC_CMD | Modifiers::COMMAND;
    window_click(&ctx, &mut app, empty);
    press(&ctx, &mut app, Key::N, cmd | Modifiers::SHIFT);
    wait(&ctx, &mut app, "新建目录");
    type_text(&ctx, &mut app, "folder");
    click_label(&ctx, &mut app, "创建");
    wait(&ctx, &mut app, "folder");
    let uploaded = location(&ctx, &mut app, "one two");
    window_click(&ctx, &mut app, uploaded);
    press(&ctx, &mut app, Key::F6, Modifiers::NONE);
    wait(&ctx, &mut app, "移动到");
    type_text(&ctx, &mut app, "folder");
    click_label(&ctx, &mut app, "确定");
    let deadline = Instant::now() + Duration::from_secs(6);
    while app.file_job.is_some() {
        window_frame(&ctx, &mut app, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        fs::read(home.join("folder/one two")).unwrap(),
        b"binary\0\xff"
    );
    wait(&ctx, &mut app, "sample");
    window_click(&ctx, &mut app, empty);
    press(&ctx, &mut app, Key::L, cmd);
    wait(&ctx, &mut app, "新建链接");
    type_text(&ctx, &mut app, "alias");
    press(&ctx, &mut app, Key::Tab, Modifiers::NONE);
    type_text(&ctx, &mut app, "folder/one two");
    click_label(&ctx, &mut app, "创建");
    wait(&ctx, &mut app, "alias");
    assert_eq!(
        fs::read_link(home.join("alias")).unwrap(),
        Path::new("folder/one two")
    );
    fs::write(home.join("fresh"), "").unwrap();
    window_click(&ctx, &mut app, empty);
    press(&ctx, &mut app, Key::F5, Modifiers::NONE);
    wait(&ctx, &mut app, "fresh");
    press(&ctx, &mut app, Key::F7, Modifiers::NONE);
    wait_for_text(&app, "remote'");
    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_native_new_file_and_invalid_names_do_not_change_the_parent() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    fs::create_dir(&home).unwrap();
    fs::write(home.join("sample"), "").unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    let sample = location(&ctx, &mut app, "sample");
    right_click(&ctx, &mut app, sample);
    wait(&ctx, &mut app, "新建文件…");
    assert!(app.files.native_new_file(&ctx));
    wait(&ctx, &mut app, "新建文件");
    type_text(&ctx, &mut app, "../escape");
    click_label(&ctx, &mut app, "创建");
    wait(&ctx, &mut app, "请输入不含斜杠的有效名称。");
    assert!(!dir.path().join("escape").exists());
    click_label(&ctx, &mut app, "取消");
    app.dispatch_menu(&ctx, Command::Connect);
    assert!(matches!(app.dialog, Some(Dialog::Server { .. })));
    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_header_targets_directory_and_property_changes_only_the_open_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    let file = home.join("sample");
    fs::create_dir(&home).unwrap();
    fs::write(&file, "test").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    let sample = location(&ctx, &mut app, "sample");
    window_click(&ctx, &mut app, sample);
    let heading = location(&ctx, &mut app, "名称");
    right_click(&ctx, &mut app, heading);
    wait(&ctx, &mut app, "属性…");
    press(&ctx, &mut app, Key::Enter, Modifiers::ALT);
    assert!(matches!(app.dialog, Some(Dialog::Filer(_))));
    wait(&ctx, &mut app, "目录");
    click_label(&ctx, &mut app, "关闭");
    right_click(&ctx, &mut app, sample);
    click_label(&ctx, &mut app, "属性…");
    wait(&ctx, &mut app, "UID / GID");
    let select_all = Modifiers::MAC_CMD | Modifiers::COMMAND;
    click_label(&ctx, &mut app, "0600");
    press(&ctx, &mut app, Key::A, select_all);
    window_frame(&ctx, &mut app, vec![Event::Paste("00777".into())]);
    click_label(&ctx, &mut app, "应用权限");
    assert!(
        app.file_job.is_none(),
        "a five-digit mode must not be truncated and applied"
    );
    wait(&ctx, &mut app, "请输入三位或四位八进制权限。");
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    click_label(&ctx, &mut app, "00777");
    press(&ctx, &mut app, Key::A, select_all);
    type_text(&ctx, &mut app, "640");
    click_label(&ctx, &mut app, "应用权限");
    let deadline = Instant::now() + Duration::from_secs(6);
    while app.file_job.is_some() {
        window_frame(&ctx, &mut app, vec![]);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o640);
    let _ = daemon.kill();
    let _ = daemon.wait();
}

#[test]
#[ignore = "starts a one-shot loopback sshd with temporary keys"]
fn ssh_filer_edits_on_double_click_and_previews_on_space() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("remote");
    let file = home.join("a.txt");
    fs::create_dir(&home).unwrap();
    fs::write(&file, "one").unwrap();
    let (ctx, mut app, mut daemon) = connect(dir.path(), &home);
    let row = location(&ctx, &mut app, "a.txt");
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let space = || vec![key(Key::Space), Event::Text(" ".into())];

    window_click(&ctx, &mut app, row);
    window_frame(&ctx, &mut app, space());
    wait(&ctx, &mut app, "预览");
    let frame = wait(&ctx, &mut app, "one");
    assert!(label_rect(&frame, "保存").is_none());
    type_text(&ctx, &mut app, "ignored");
    wait(&ctx, &mut app, "one");
    window_frame(&ctx, &mut app, space());
    assert!(app.dialog.is_none());
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    // The list has the focus again, so the preview opens a second time.
    window_frame(&ctx, &mut app, space());
    assert!(app.dialog.is_some());
    wait(&ctx, &mut app, "one");
    window_frame(&ctx, &mut app, vec![key(Key::Escape)]);
    assert!(app.dialog.is_none());

    for _ in 0..2 {
        window_click(&ctx, &mut app, row);
    }
    wait(&ctx, &mut app, "编辑文件");
    wait(&ctx, &mut app, "one");
    type_text(&ctx, &mut app, "two ");
    wait(&ctx, &mut app, "two one");
    // Neither closing nor quitting discards the changes without asking.
    window_frame(&ctx, &mut app, vec![key(Key::Escape)]);
    wait(&ctx, &mut app, "更改尚未保存。");
    app.run(&ctx, Command::Quit);
    assert!(matches!(app.dialog, Some(Dialog::Document(_))));
    click_label(&ctx, &mut app, "保存");
    wait(&ctx, &mut app, "已保存");
    assert_eq!(fs::read(&file).unwrap(), b"two one");

    fs::write(&file, "elsewhere").unwrap();
    click_label(&ctx, &mut app, "two one");
    type_text(&ctx, &mut app, "!");
    press(
        &ctx,
        &mut app,
        Key::S,
        Modifiers::MAC_CMD | Modifiers::COMMAND,
    );
    wait(
        &ctx,
        &mut app,
        "服务器上的文件已被修改，尚未保存。再次保存将覆盖它。",
    );
    assert_eq!(fs::read(&file).unwrap(), b"elsewhere");
    click_label(&ctx, &mut app, "保存");
    wait(&ctx, &mut app, "已保存");
    assert_eq!(fs::read(&file).unwrap().len(), "two one!".len());
    type_text(&ctx, &mut app, "?");
    click_label(&ctx, &mut app, "关闭");
    click_label(&ctx, &mut app, "放弃更改");
    assert!(app.dialog.is_none());
    assert_eq!(fs::read(&file).unwrap().len(), "two one!".len());

    // Not a single key reached the shell, which echoes its input.
    let shell = app.active().unwrap().text();
    assert_eq!(shell.trim(), "");
    let _ = daemon.kill();
    let _ = daemon.wait();
}
