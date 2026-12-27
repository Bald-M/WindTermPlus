use super::*;

#[test]
fn first_sender_frame_keeps_pasted_lines_for_review() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    window_click(&ctx, &mut app, egui::pos2(45., 479.));
    window_frame(&ctx, &mut app, vec![Event::Paste("one\ntwo".into())]);
    assert!(app.dialog.is_none());
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    assert!(
        matches!(&app.dialog, Some(Dialog::Paste { id, text, delivery:Some(_) }) if *id == main && text=="one\ntwo")
    );
    assert!(!app.active().unwrap().text().contains("one"));
}

#[test]
fn sender_multiline_insert_requires_review_for_the_active_main_pane() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    window_click(&ctx, &mut app, egui::pos2(45., 479.));
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(55., 531.));
    window_frame(&ctx, &mut app, vec![Event::Paste("one\ntwo".into())]);
    assert!(app.dialog.is_none());
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    assert!(
        matches!(&app.dialog, Some(Dialog::Paste { id, text, .. }) if *id == main && text == "one\ntwo")
    );
    assert!(!app.active().unwrap().text().contains("one"));
}

#[test]
fn leaving_the_sender_cancels_pending_lines_instead_of_redirecting_them() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    let dock = app.desk.active_id().unwrap();
    let main = open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::ShowSender);
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(56., 533.));
    window_frame(&ctx, &mut app, vec![Event::Paste("first\nsecond\n".into())]);
    window_click(&ctx, &mut app, egui::pos2(16., 506.));
    activate(&ctx, &mut app, "确认粘贴");
    window_frame(&ctx, &mut app, vec![]);
    wait_for_text(&app, "first");
    assert!(!app.active().unwrap().text().contains("second"));
    app.run(&ctx, Command::Focus(dock));
    window_frame(&ctx, &mut app, vec![]);
    assert!(!app.sender.running());
    assert!(!app.active().unwrap().text().contains("second"));
    app.run(&ctx, Command::Focus(main));
    assert!(!app.active().unwrap().text().contains("second"));
}

#[test]
fn expanded_sender_never_sends_unreviewed_keypresses_to_an_invisible_main_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    app.run(&ctx, Command::ShowSender);
    window_frame(&ctx, &mut app, vec![]);
    window_click(&ctx, &mut app, egui::pos2(1112., 480.));
    window_frame(&ctx, &mut app, vec![]);
    assert!(app.docks.layout.expanded);
    send(
        &ctx,
        &mut app,
        vec![Event::Text("unreviewed".into()), enter()],
    );
    app.run(&ctx, Command::New);
    app.run(&ctx, Command::ClosePane);
    send(&ctx, &mut app, vec![Event::Text("visible".into()), enter()]);
    wait_for_text(&app, "visible");
    assert!(!app.active().unwrap().text().contains("unreviewed"));
}
