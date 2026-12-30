use super::*;
use crate::ui::command::Others;

fn titles(app: &TerminalApp) -> Vec<String> {
    app.desk
        .tabs
        .iter()
        .filter(|t| t.group == Group::Main)
        .flat_map(|t| {
            t.root
                .ids()
                .into_iter()
                .map(|id| t.title(&app.desk.panes[&id]))
        })
        .collect()
}

#[test]
fn repeated_sessions_are_numbered_and_a_split_starts_afresh() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let open = |app: &mut TerminalApp| {
        let target = Target::Local(Shell::Sh, std::env::temp_dir(), Default::default());
        app.desk.open(target, &app.cfg, &ctx, None)
    };
    open(&mut app);
    let second = open(&mut app);
    open(&mut app);
    assert_eq!(titles(&app), ["sh", "sh:2", "sh:3"]);
    app.close(&ctx, second, true);
    assert_eq!(titles(&app), ["sh", "sh:3"]);
    open(&mut app);
    assert_eq!(titles(&app), ["sh", "sh:3", "sh:2"]);
    app.run(&ctx, Command::Split(Axis::Across));
    assert_eq!(titles(&app), ["sh", "sh:3", "sh:2", "sh"]);
}

#[test]
fn output_in_the_background_marks_a_session_until_it_is_visited() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let first = open_main_with_cat(&ctx, &mut app, dir.path());
    let second = open_main_with_cat(&ctx, &mut app, dir.path());
    let wait = |app: &mut TerminalApp| {
        for _ in 0..200 {
            window_frame(&ctx, app, vec![]);
            if app.desk.panes[&first].unread {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let pane = app.desk.panes.get_mut(&first).unwrap();
    let session = pane.session.as_mut().unwrap();
    session.take_output();
    session.started = Instant::now() - Duration::from_secs(5);
    session.input(b"news\n".to_vec());
    wait(&mut app);
    assert!(app.desk.panes[&first].unread);
    assert!(!app.desk.panes[&second].unread);
    app.run(&ctx, Command::Focus(first));
    window_frame(&ctx, &mut app, vec![]);
    assert!(!app.desk.panes[&first].unread);
}

#[test]
fn an_ended_session_explains_itself_and_enter_opens_it_again() {
    const NOTICE: &str = "会话已断开，按 Enter 重新连接。";
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let id = open_main_with_cat(&ctx, &mut app, dir.path());
    assert!(label_rect(&window_frame(&ctx, &mut app, vec![]), NOTICE).is_none());
    app.run(&ctx, Command::Disconnect(id));
    activate(&ctx, &mut app, "断开");
    for _ in 0..2 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let notice = label_rect(&out, NOTICE).expect("the notice of an ended session");
    window_click(&ctx, &mut app, egui::pos2(947.5, notice.center().y));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(
        label_rect(&out, NOTICE).is_none(),
        "the notice can be closed"
    );
    window_frame(&ctx, &mut app, vec![Event::Text("x".into())]);
    assert!(!app.desk.panes[&id].live(), "only Enter reconnects");
    let release = Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    // The key that ended a session may still be down and repeat.
    app.enter_down = true;
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(!app.desk.panes[&id].live());
    window_frame(&ctx, &mut app, vec![release]);
    window_frame(&ctx, &mut app, vec![enter()]);
    assert!(app.desk.panes[&id].live());
    assert_eq!(app.desk.active_id(), Some(id));
}

#[test]
fn closing_several_tabs_asks_once_and_spares_the_chosen_one() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    open_main_with_cat(&ctx, &mut app, dir.path());
    let kept = open_main_with_cat(&ctx, &mut app, dir.path());
    let last = open_main_with_cat(&ctx, &mut app, dir.path());
    app.cfg.interface.confirm_tab = true;
    app.run(&ctx, Command::CloseTabs(Others::After(kept)));
    assert!(matches!(&app.dialog, Some(Dialog::CloseTabs(ids)) if *ids == [last]));
    activate(&ctx, &mut app, "取消");
    assert_eq!(titles(&app).len(), 3);
    app.cfg.interface.confirm_tab = false;
    app.run(&ctx, Command::CloseTabs(Others::All(Group::Shell)));
    assert_eq!(titles(&app).len(), 3, "the dock has its own tabs");
    assert!(!app.desk.panes.contains_key(&dock));
    app.run(&ctx, Command::CloseTabs(Others::But(kept)));
    assert_eq!(app.desk.panes.keys().copied().collect::<Vec<_>>(), [kept]);
}

#[test]
fn menus_open_and_run_from_the_keyboard_without_reaching_the_shell() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    let key = |key| Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    window_click(&ctx, &mut app, egui::pos2(22., 15.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "新建会话…").is_some());
    window_frame(&ctx, &mut app, vec![key(Key::Escape)]);
    window_frame(&ctx, &mut app, vec![]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(label_rect(&out, "新建会话…").is_none());
    window_click(&ctx, &mut app, egui::pos2(22., 15.));
    window_frame(&ctx, &mut app, vec![key(Key::ArrowDown)]);
    window_frame(&ctx, &mut app, vec![]);
    let focused = ctx.memory(|m| m.focused()).unwrap();
    let at = ctx.read_response(focused).unwrap().rect;
    let out = window_frame(&ctx, &mut app, vec![]);
    let first = label_rect(&out, "新建会话…").unwrap();
    // The next row starts another copy of this program. Never reach it.
    assert!(
        at.contains(first.center()),
        "the first arrow takes the first row"
    );
    window_frame(&ctx, &mut app, vec![key(Key::Enter)]);
    window_frame(&ctx, &mut app, vec![]);
    assert!(matches!(app.dialog, Some(Dialog::Server { .. })));
    assert_eq!(app.active().unwrap().inputs.get(), 0);
}

#[test]
fn horizontal_split_places_the_views_side_by_side() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    window_click(&ctx, &mut app, egui::pos2(914., 45.));
    click_label(&ctx, &mut app, "左右分屏");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let (a, b) = (
        label_rect(&out, "A").expect("first group"),
        label_rect(&out, "B").expect("second group"),
    );
    assert!(a.right() < b.left());
    assert!((a.center().y - b.center().y).abs() < 1.);
}

/// A `cat` whose screen shows a prompt with a command and its output.
fn desk_with_history(dir: &std::path::Path) -> (Context, TerminalApp, u64) {
    let (ctx, mut app) = desk("/bin/cat", &[], dir.into());
    let id = open_main_with_cat(&ctx, &mut app, dir);
    app.desk.panes[&id]
        .session
        .as_ref()
        .unwrap()
        .input(b"demo $ echo one\nresult\n".to_vec());
    wait_for_text(&app, "result");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    (ctx, app, id)
}

fn labels(out: &egui::FullOutput, label: &str) -> Vec<Rect> {
    let rect = |s: &egui::epaint::ClippedShape| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect()),
        _ => None,
    };
    out.shapes.iter().filter_map(rect).collect()
}

#[test]
fn a_command_of_the_outline_runs_only_when_it_is_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app, id) = desk_with_history(dir.path());
    let sent = |app: &TerminalApp| app.desk.panes[&id].session.as_ref().unwrap().inputs.get();
    for (label, sends) in [("复制", 0), ("复制到终端", 1), ("执行", 0)] {
        let before = sent(&app);
        let out = window_frame(&ctx, &mut app, vec![]);
        let row = labels(&out, "echo one")
            .into_iter()
            .find(|r| r.left() > 960.)
            .expect("the outline lists the command");
        right_click(&ctx, &mut app, row.center());
        assert_eq!(sent(&app), before, "opening the menu sends nothing");
        let out = window_frame(&ctx, &mut app, vec![]);
        // The menu is drawn above the panels.
        let item = *labels(&out, label).last().expect(label);
        window_click(&ctx, &mut app, item.center());
        window_frame(&ctx, &mut app, vec![]);
        assert_eq!(sent(&app) - before, sends, "{label}");
    }
    let (notice, _) = app.notice.as_ref().expect("a busy terminal is refused");
    assert_eq!(notice, "终端当前不在空的命令提示符处");
}

#[test]
fn shift_delete_copies_a_selection_and_otherwise_belongs_to_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app, _) = desk_with_history(dir.path());
    let delete = || Event::Key {
        key: Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    let before = app.active().unwrap().inputs.get();
    send(&ctx, &mut app, vec![delete()]);
    assert_eq!(app.active().unwrap().inputs.get(), before + 1);
    app.run(&ctx, Command::SelectAll);
    send(&ctx, &mut app, vec![delete()]);
    assert_eq!(app.active().unwrap().inputs.get(), before + 1);
}

#[test]
fn a_hidden_menu_bar_can_be_shown_from_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::ToggleMenu);
    app.run(&ctx, Command::ToggleQuick);
    right_click(&ctx, &mut app, egui::pos2(650., 300.));
    click_label(&ctx, &mut app, "显示菜单栏");
    assert!(app.docks.layout.menu);
}

#[test]
fn closed_sessions_can_be_opened_again() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let id = app.desk.active_id().unwrap();
    let open = |app: &mut TerminalApp, shell| {
        let target = Target::Local(shell, std::env::temp_dir(), Default::default());
        app.open(&ctx, target, None);
        app.desk.active_id().unwrap()
    };
    let urls = |app: &TerminalApp| app.recent.iter().map(Target::url).collect::<Vec<_>>();
    let (first, second) = (open(&mut app, Shell::Sh), open(&mut app, Shell::Bash));
    assert!(urls(&app).is_empty());
    app.close(&ctx, first, true);
    app.close(&ctx, second, true);
    let expected = ["shell://shell sessions/bash", "shell://shell sessions/sh"];
    assert_eq!(urls(&app), expected);
    let keys = Modifiers::MAC_CMD | Modifiers::SHIFT;
    app.run(&ctx, app.cfg.shortcut(Key::T, keys).unwrap());
    assert_eq!(titles(&app), ["bash"]);
    assert_eq!(urls(&app), expected[1..]);
    assert!(app.desk.panes.contains_key(&id));
    app.run(&ctx, Command::ClearRecent);
    assert!(urls(&app).is_empty());
}

#[test]
fn the_address_list_shows_recent_sessions_once() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.docks.shells = vec![Shell::Sh, Shell::Bash];
    let mut open = |shell| {
        let target = Target::Local(shell, std::env::temp_dir(), Default::default());
        app.open(&ctx, target, None);
        app.desk.active_id().unwrap()
    };
    let (_, bash) = (open(Shell::Sh), open(Shell::Bash));
    app.close(&ctx, bash, true);
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(923., 75.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert_eq!(labels(&out, "已打开").len(), 1);
    assert_eq!(labels(&out, "最近").len(), 1);
    let row = Target::Local(Shell::Bash, std::env::temp_dir(), Default::default()).location();
    assert_eq!(labels(&out, &row).len(), 1);
    click_label(&ctx, &mut app, &row);
    assert_eq!(titles(&app), ["sh", "bash"]);
    assert!(app.recent.is_empty());
}

#[test]
fn a_recent_connection_hides_only_its_own_saved_row() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.docks.shells.clear();
    let server = |name: &str, identity: &str| Server {
        name: name.into(),
        host: "host.invalid".into(),
        identity: identity.into(),
        ..Default::default()
    };
    app.cfg.servers = vec![server("first", ""), server("second", "/tmp/example-key")];
    app.recent = vec![Target::Remote(Protocol::Ssh, app.cfg.servers[0].clone())];
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(923., 75.));
    let out = window_frame(&ctx, &mut app, vec![]);
    for name in ["first", "second"] {
        let row = format!("ssh://host.invalid - {name}");
        assert_eq!(labels(&out, &row).len(), 1, "{name}");
    }
}

#[test]
fn wide_side_docks_leave_room_in_every_window() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.run(&ctx, Command::New);
    for widths in [[0.9, 0.1], [0.1, 0.9], [0.9, 0.9], [0., 0.]] {
        for extent in [vec2(1160., 740.), vec2(1000., 700.), vec2(650., 455.)] {
            app.docks.widths = widths;
            sized_frame(&ctx, &mut app, extent, vec![]);
        }
    }
}

/// Opens four sessions in the main area and returns their panes.
fn four_tabs(ctx: &Context, app: &mut TerminalApp) -> Vec<u64> {
    (0..4)
        .map(|_| {
            let target = Target::Local(Shell::Sh, std::env::temp_dir(), Default::default());
            app.open(ctx, target, None);
            app.desk.active_id().unwrap()
        })
        .collect()
}

fn move_to(ctx: &Context, app: &mut TerminalApp, at: egui::Pos2) {
    window_frame(ctx, app, vec![Event::PointerMoved(at)]);
}

#[test]
fn resting_on_a_tab_opens_it_once_and_can_be_turned_off() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let ids = four_tabs(&ctx, &mut app);
    window_frame(&ctx, &mut app, vec![]);
    let first = egui::pos2(230., 46.);
    let settle = |app: &mut TerminalApp| {
        for _ in 0..40 {
            window_frame(&ctx, app, vec![]);
        }
    };
    app.cfg.interface.hover_tab = 0.;
    move_to(&ctx, &mut app, first);
    settle(&mut app);
    assert_eq!(app.desk.active_id(), Some(ids[3]));
    app.cfg.interface.hover_tab = 0.2;
    move_to(&ctx, &mut app, egui::pos2(600., 300.));
    move_to(&ctx, &mut app, first);
    assert_eq!(app.desk.active_id(), Some(ids[3]));
    settle(&mut app);
    assert_eq!(app.desk.active_id(), Some(ids[0]));
    // The pointer stays, so the keyboard decides from here.
    app.run(&ctx, Command::Select(2));
    settle(&mut app);
    assert_eq!(app.desk.active_id(), Some(ids[2]));
}

#[test]
fn hovering_the_dock_leaves_the_keyboard_in_the_main_area() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let main = four_tabs(&ctx, &mut app)[0];
    app.run(&ctx, Command::DockShell);
    app.run(&ctx, Command::DockShell);
    let dock = app.desk.active_id().unwrap();
    assert_eq!(app.desk.tab_of(dock).unwrap().group, Group::Shell);
    app.run(&ctx, Command::Focus(main));
    app.run(&ctx, Command::HoverTab(dock));
    assert_eq!(app.desk.active_id(), Some(main));
}

#[test]
fn a_schemeless_pane_reports_none() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let id = open_main_with_cat(&ctx, &mut app, &std::env::temp_dir());
    for plain in [true, false] {
        app.run(&ctx, Command::Plain(id, plain));
        let output = window_frame(&ctx, &mut app, vec![]);
        assert_eq!(label_rect(&output, "none").is_some(), plain);
    }
}

/// Presses and releases the primary button several frames apart.
fn slow_click(ctx: &Context, app: &mut TerminalApp, at: egui::Pos2) {
    move_to(ctx, app, at);
    for pressed in [true, false] {
        let event = Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for events in [vec![event], vec![], vec![]] {
            window_frame(ctx, app, events);
        }
    }
}

#[test]
fn a_background_tab_closes_on_the_first_click() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.interface.hover_tab = 0.;
    let ids = four_tabs(&ctx, &mut app);
    window_frame(&ctx, &mut app, vec![]);
    slow_click(&ctx, &mut app, egui::pos2(276., 46.));
    assert_eq!(app.desk.active_id(), Some(ids[3]));
    assert!(app.dialog.is_some() || !app.desk.panes.contains_key(&ids[0]));
}

#[test]
fn a_tab_stays_while_the_address_is_edited_or_a_selection_ends_on_it() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let ids = four_tabs(&ctx, &mut app);
    let settle = |app: &mut TerminalApp| {
        for _ in 0..40 {
            window_frame(&ctx, app, vec![]);
        }
    };
    window_frame(&ctx, &mut app, vec![]);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let (text, tab) = (egui::pos2(600., 300.), egui::pos2(230., 46.));
    move_to(&ctx, &mut app, text);
    window_frame(&ctx, &mut app, vec![button(text, true)]);
    move_to(&ctx, &mut app, tab);
    settle(&mut app);
    window_frame(&ctx, &mut app, vec![button(tab, false)]);
    settle(&mut app);
    assert_eq!(app.desk.active_id(), Some(ids[3]));

    slow_click(&ctx, &mut app, egui::pos2(700., 76.));
    assert!(TerminalApp::editing(&ctx));
    move_to(&ctx, &mut app, tab);
    settle(&mut app);
    assert!(TerminalApp::editing(&ctx));
    assert_eq!(app.desk.active_id(), Some(ids[3]));
}

#[test]
fn dragging_a_tab_past_its_neighbours_moves_it() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.interface.hover_tab = 0.;
    let ids = four_tabs(&ctx, &mut app);
    window_frame(&ctx, &mut app, vec![]);
    let order = |app: &TerminalApp| -> Vec<u64> {
        let main = app.desk.tabs.iter().filter(|t| t.group == Group::Main);
        main.map(|t| t.active).collect()
    };
    let before = order(&app);
    let button = |x, pressed| Event::PointerButton {
        pos: egui::pos2(x, 46.),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    move_to(&ctx, &mut app, egui::pos2(230., 46.));
    window_frame(&ctx, &mut app, vec![button(230., true)]);
    for x in [250., 300., 360., 440., 480., 480.] {
        move_to(&ctx, &mut app, egui::pos2(x, 46.));
    }
    window_frame(&ctx, &mut app, vec![button(480., false)]);
    let after = order(&app);
    assert_eq!(app.desk.active_id(), Some(before[0]));
    assert_eq!(after.iter().position(|id| *id == before[0]), Some(2));
    assert_eq!(after.len(), before.len());
    assert!(ids.iter().all(|id| after.contains(id)));
}

#[test]
fn arrows_beside_crowded_tabs_scroll_without_switching() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.cfg.interface.hover_tab = 0.;
    for _ in 0..3 {
        four_tabs(&ctx, &mut app);
    }
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let active = app.desk.active_id();
    let click = |app: &mut TerminalApp| {
        window_frame(&ctx, app, click_and_type(egui::pos2(203., 46.), vec![]));
        window_frame(&ctx, app, vec![]);
        window_frame(&ctx, app, vec![])
    };
    let first = |out: &egui::FullOutput| {
        out.shapes.iter().any(|s| match &s.shape {
            // The bottom dock may have a tab with the same name.
            egui::Shape::Text(t) => {
                t.galley.text() == "1.sh" && t.pos.y < 60. && s.clip_rect.contains(t.pos)
            }
            _ => false,
        })
    };
    let mut out = click(&mut app);
    assert!(!first(&out));
    for _ in 0..12 {
        out = click(&mut app);
    }
    assert!(first(&out));
    assert_eq!(app.desk.active_id(), active);
}

#[test]
fn renaming_reaches_the_tab_from_every_pane_of_a_split() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    let first = app.desk.active_id().unwrap();
    app.run(&ctx, Command::Split(Axis::Across));
    assert_ne!(app.desk.active_id(), Some(first));
    app.run(&ctx, Command::Rename(first));
    modal_frame(&ctx, &mut app, vec![]);
    modal_frame(&ctx, &mut app, vec![Event::Text("renamed".into())]);
    activate(&ctx, &mut app, "确定");
    let tab = app.desk.tab_of(first).unwrap();
    assert!(tab.custom_title.contains("renamed"));
}

#[test]
fn terminal_menu_has_no_shortcuts_and_applies_color_to_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app, _) = desk_with_history(dir.path());
    let point = egui::pos2(505., 145.);
    right_click(&ctx, &mut app, point);
    let out = window_frame(&ctx, &mut app, vec![]);
    let mut previous = 0.;
    for label in [
        "复制命令",
        "粘贴选中文本",
        "高亮文本…",
        "在线搜索",
        "清屏",
        "全部清除",
        "选择命令",
        "跳到上一条命令",
        "跳到下一条命令",
        "会话触发器…",
        "二进制传输",
        "日志",
        "重置",
    ] {
        let y = label_rect(&out, label)
            .unwrap_or_else(|| panic!("{label}"))
            .center()
            .y;
        assert!(y > previous, "{label}");
        previous = y;
    }
    assert!(!out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("Meta+") || t.galley.text().contains("Ctrl+Shift+"))));
    click_label(&ctx, &mut app, "选择命令");
    assert_eq!(app.selected_text().as_deref(), Some("echo one"));
    right_click(&ctx, &mut app, point);
    for _ in 0..10 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let out = window_frame(&ctx, &mut app, vec![]);
    let colors: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Circle(c)
                if c.radius == 5.5 && popup::COLORS.map(theme::hex).contains(&c.fill) =>
            {
                Some(c.center)
            }
            _ => None,
        })
        .collect();
    assert_eq!(colors.len(), 7);
    window_click(&ctx, &mut app, colors[2]);
    assert_eq!(app.active().unwrap().highlights[2], "echo one");
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(out.shapes.iter().any(
        |s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == theme::hex(popup::COLORS[2]))
    ));
    app.run(&ctx, Command::ResetHighlights);
    assert!(
        app.active()
            .unwrap()
            .highlights
            .iter()
            .all(String::is_empty)
    );
}

#[test]
fn terminal_shortcuts_clear_screen_and_history_separately() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app, _) = desk_with_history(dir.path());
    let cmd = Modifiers::MAC_CMD;
    let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
    let (edit, clear, history) = if cfg!(target_os = "macos") {
        (cmd | Modifiers::ALT, cmd, (Key::L, cmd | Modifiers::SHIFT))
    } else {
        (
            ctrl_shift,
            ctrl_shift | Modifiers::ALT,
            (Key::K, ctrl_shift),
        )
    };
    let shortcut = |key, mods| Settings::default().shortcut(key, mods).unwrap();
    assert_eq!(shortcut(Key::L, edit), Command::FocusCommandBar);
    assert_eq!(
        shortcut(Key::Slash, Modifiers::CTRL | Modifiers::SHIFT),
        Command::SelectPromptInput(None)
    );
    let before = app.active().unwrap().inputs.get();
    app.run(&ctx, shortcut(Key::L, clear));
    let session = app.active().unwrap();
    assert!(session.text().contains("echo one"));
    assert_eq!(session.grid.lock().grid().cursor.point.line.0, 0);
    app.run(&ctx, shortcut(history.0, history.1));
    assert!(!app.active().unwrap().text().contains("echo one"));
    assert_eq!(app.active().unwrap().inputs.get(), before);
}

#[test]
fn an_open_search_leaves_enter_and_escape_to_other_editors_and_dialogs() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    four_tabs(&ctx, &mut app);
    let press = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    app.run(&ctx, Command::Find);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![]);
    slow_click(&ctx, &mut app, egui::pos2(700., 76.));
    let address = ctx.memory(|m| m.focused()).unwrap();
    assert_ne!(address, Search::editor_id());
    app.docks.address = "host.invalid".into();
    window_frame(&ctx, &mut app, vec![press(Key::Enter)]);
    let Some(Dialog::Server { draft, .. }) = app.dialog.take() else {
        panic!("the address bar did not get the key");
    };
    assert_eq!(draft.host, "host.invalid");

    let id = app.desk.active_id().unwrap();
    app.find.get_or_insert_default();
    app.run(&ctx, Command::Rename(id));
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![press(Key::Escape)]);
    assert!(app.dialog.is_none() && app.find.is_some());
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![press(Key::Escape)]);
    assert!(app.find.is_none());
}
