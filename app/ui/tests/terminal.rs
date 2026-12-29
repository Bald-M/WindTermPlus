use super::*;

#[test]
fn small_type_does_not_hide_the_terminal_at_the_toolbar_threshold() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    app.docks.layout.bottom = false;
    app.run(&ctx, Command::New);
    app.run(&ctx, Command::Split(Axis::Down));
    let id = app.desk.active_id().unwrap();
    app.desk.panes.get_mut(&id).unwrap().session = Session::spawn(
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
    send(&ctx, &mut app, vec![Event::Text("Q".into())]);
    wait_for_text(&app, "Q");
    for (theme, chrome_height) in [
        (crate::settings::Theme::Dark, 84.),
        (crate::settings::Theme::Light, 94.),
    ] {
        theme::apply(&ctx, theme);
        for (size, row) in [(10., 14.), (11., 15.)] {
            app.cfg.font_size = size;
            let Node::Split { fraction, .. } = &mut app.desk.active_tab_mut().unwrap().root else {
                unreachable!()
            };
            *fraction = 1. - (chrome_height + row) / 650.;
            for _ in 0..2 {
                window_frame(&ctx, &mut app, vec![]);
            }
            let out = window_frame(&ctx, &mut app, vec![]);
            assert!(
                label_rect(&out, "Q").is_some(),
                "missing active pane at {size} pt in {theme:?}"
            );
        }
    }
}

#[test]
fn status_tracks_logical_lines_across_wraps_scrollback_and_resize() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    send(
        &ctx,
        &mut app,
        vec![Event::Text(format!("{}END", "W".repeat(335)))],
    );
    wait_for_text(&app, "END");
    for extent in [vec2(1160., 740.), vec2(690., 455.), vec2(1160., 740.)] {
        sized_frame(&ctx, &mut app, extent, vec![]);
        let out = sized_frame(&ctx, &mut app, extent, vec![]);
        let col = app
            .active()
            .unwrap()
            .grid
            .lock()
            .grid()
            .cursor
            .point
            .column
            .0;
        assert!(
            label_rect(&out, &format!("行 1  字符 {col}")).is_some(),
            "wrapped line at {extent:?}"
        );
        let end = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "W" => {
                    Some(t.visual_bounding_rect().right())
                }
                _ => None,
            })
            .fold(0_f32, f32::max);
        let arrow = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Path(path)
                    if path.stroke.color
                        == egui::epaint::ColorMode::Solid(egui::Color32::from_rgb(0, 160, 192)) =>
                {
                    Some(path.visual_bounding_rect().left())
                }
                _ => None,
            })
            .fold(f32::INFINITY, f32::min);
        assert!(
            arrow.is_finite() && arrow >= end,
            "arrow {arrow}, text {end}"
        );
    }
}

#[test]
#[cfg(target_os = "macos")]
fn command_history_and_terminal_cover_the_same_prompt_symbols() {
    let (ctx, mut app) = desk("/bin/cat", &[], std::env::temp_dir());
    window_frame(&ctx, &mut app, vec![]);
    for font in [
        egui::FontId::proportional(12.),
        egui::FontId::monospace(13.),
    ] {
        assert!(
            ctx.fonts_mut(|fonts| fonts.has_glyphs(&font, "✓ 中文输入")),
            "{font:?}"
        );
    }
}

#[test]
fn whole_word_search_counts_matches_without_matching_inside_words() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &["-c", "echo 'cat Cat CAT bobcat cats'; read -r text"],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "cats");
    app.run(&ctx, Command::Find);
    app.find.as_mut().unwrap().word = true;
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![Event::Text("CAT".into())]);
    window_click(&ctx, &mut app, egui::pos2(1093., 662.));
    assert_eq!(app.find.as_ref().unwrap().count, Some(3));
    window_click(&ctx, &mut app, egui::pos2(834., 662.));
    window_click(&ctx, &mut app, egui::pos2(1093., 662.));
    assert_eq!(app.find.as_ref().unwrap().count, Some(1));
}

/// Whether a folded block shows its button with three dots.
fn folded(output: &egui::FullOutput) -> bool {
    let dots = output.shapes.iter().filter(|s| {
        matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "."
            && t.galley.job.sections[0].format.color == egui::Color32::from_gray(128))
    });
    dots.count() == 3
}

#[test]
fn collapsed_command_output_keeps_the_grid_and_pointer_selection_intact() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'test $ ls\\r\\nfile.txt\\r\\ntest $ echo done\\r\\ndone\\r\\ntest $ '; read -r text",
        ],
        dir.path().into(),
    );
    wait_for_text(&app, "file.txt");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    let output = window_frame(&ctx, &mut app, vec![]);
    assert!(
        output
            .shapes
            .iter()
            .any(|shape| matches!(&shape.shape, egui::Shape::Text(t)
        if t.galley.text() == "l" && t.override_text_color == Some(theme::hex(0x66d9ef)))),
        "default command echo should be highlighted"
    );
    let original = app.active().unwrap().text();
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(folded(&out), "collapsed block indicator");
    let start = egui::pos2(138., 563.);
    let end = egui::pos2(167., 563.);
    for (pos, pressed) in [(start, true), (end, true), (end, false)] {
        let mut events = vec![Event::PointerMoved(pos)];
        if pos == start || !pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        window_frame(&ctx, &mut app, events);
    }
    assert_eq!(app.active().unwrap().copy().as_deref(), Some("done"));
    assert_eq!(app.active().unwrap().text(), original);
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(!folded(&out));
}

#[test]
fn search_reveals_a_matching_line_inside_a_folded_block() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "printf 'test $ ls\\nfile.txt\\ntest $ '; read -r text",
        ],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "file.txt");
    for _ in 0..3 {
        window_frame(&ctx, &mut app, vec![]);
    }
    window_click(&ctx, &mut app, egui::pos2(124., 527.));
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(folded(&out));
    app.run(&ctx, Command::Find);
    window_frame(&ctx, &mut app, vec![]);
    window_frame(&ctx, &mut app, vec![Event::Text("file.txt".into())]);
    let out = window_frame(&ctx, &mut app, vec![]);
    assert!(!folded(&out));
    assert_eq!(app.active().unwrap().copy().as_deref(), Some("file.txt"));
}

#[test]
fn dragging_the_side_separator_resizes_the_live_grid() {
    let dir = tempfile::tempdir().unwrap();
    let (ctx, mut app) = desk("/bin/cat", &[], dir.path().into());
    open_main_with_cat(&ctx, &mut app, dir.path());
    let from = egui::pos2(193.5, 190.);
    let to = egui::pos2(273.5, 190.);
    for (pos, pressed) in [(from, Some(true)), (to, None), (to, Some(false))] {
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        window_frame(&ctx, &mut app, events);
    }
    window_frame(&ctx, &mut app, vec![]);
    assert_eq!(app.active().unwrap().size.num_cols, 67);
}

#[test]
fn clearing_history_does_not_send_control_bytes_to_the_child() {
    let (ctx, mut app) = desk(
        "/bin/sh",
        &[
            "-c",
            "i=0; while [ $i -lt 50 ]; do echo line-$i; i=$((i+1)); done; echo READY; read -r var; test \"$var\" = exact && echo CLEAN || echo CORRUPT",
        ],
        std::env::temp_dir(),
    );
    wait_for_text(&app, "READY");
    app.active().unwrap().find("line-1", false, false);
    app.run(&ctx, Command::Clear);
    send(&ctx, &mut app, vec![Event::Text("exact".into()), enter()]);
    for _ in 0..200 {
        if app.active().unwrap().exited() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let session = app.active().unwrap();
    assert!(session.text().contains("CLEAN"));
    assert!(!session.text().contains("line-1"));
    assert!(session.copy().is_none());
}
