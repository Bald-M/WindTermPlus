use super::*;

impl TerminalApp {
    pub(super) fn status(&self, ui: &mut Ui, p: Palette, r: Rect, pending: &mut Option<Command>) {
        let lang = self.cfg.language;
        let ui = &mut sub_ui(ui, r, "status");
        let y = r.center().y + 0.5;
        let single_scale = ui.ctx().pixels_per_point() == 1.;
        let main = self
            .desk
            .current(Group::Main)
            .map(|t| &self.desk.panes[&t.active]);
        let found = self.find.as_ref().filter(|f| !f.query.is_empty());
        let count = found
            .and_then(|f| f.count)
            .map(|n| crate::language::local_format!(lang, "{n} matches", "找到 {n} 个"));
        let (message, color) = if let Some(f) = found {
            let (msg, bg) = if f.miss {
                (lang.pick("No matches", "未找到"), p.danger)
            } else {
                (
                    count.as_deref().unwrap_or(lang.pick("Found", "已找到")),
                    p.accent,
                )
            };
            ui.painter().rect_filled(r, 0., bg);
            (msg, p.on_accent)
        } else {
            (lang.pick("Ready", "就绪"), p.text)
        };
        text(
            ui,
            pos2(r.left() + 22., y),
            Align2::LEFT_CENTER,
            message,
            12.,
            color,
        );
        let fields = main
            .and_then(|pane| Some((pane, pane.session.as_ref().ok()?)))
            .map(|(pane, session)| {
                let (row, col) = session.lines.cursor;
                let sz = session.size;
                let system = if pane.plain {
                    "none"
                } else if matches!(pane.target, Target::Local(..)) {
                    std::env::consts::OS
                } else {
                    pane.target.kind(lang)
                };
                [
                    system.into(),
                    crate::language::local_format!(
                        lang,
                        "Ln {row}  Ch {col} ",
                        "行 {row}  字符 {col} "
                    ),
                    crate::language::local_format!(
                        lang,
                        "Window {}×{}",
                        "窗口 {}×{}",
                        sz.num_lines,
                        sz.num_cols
                    ),
                    lang.pick("Remote Mode", "远程模式").into(),
                ]
            });
        let field_width = |ui: &Ui, field: &String| (label_width(ui, field) + 22.).ceil();
        let date = chrono::Local::now().format("%Y/%-m/%-d %-H:%M").to_string();
        let english = lang == crate::Language::English;
        // In a narrow window the margin, the date and the link give way
        // before the fields do.
        let mut lack = 0.;
        if let Some(fields) = &fields
            && r.width() > 735.
        {
            let right = if english { 306. } else { 249. };
            let fields: f32 = fields.iter().map(|f| field_width(ui, f) + 6.).sum();
            let left = r.right() - right - theme::ui_width(&date) - 13. - fields;
            lack = (r.left() + 66. - left).clamp(0., 90.);
        }
        let margin = lack.min(8.);
        let date_cut = ((lack - margin) * 0.31).round();
        let link_cut = lack - margin - date_cut;
        let mut x = r.right() - 20. + margin;
        let lock = hit(
            ui,
            Rect::from_center_size(
                pos2(x - if english { 53. } else { 25. }, y),
                vec2(if english { 109. } else { 60. }, 22.),
            ),
            lang.pick("Lock Screen", "锁屏"),
        );
        icons::color_symbol(
            ui,
            pos2(
                x - if english { 99. } else { 42. },
                if single_scale { y.floor() } else { y + 0.5 },
            ),
            icons::ColorSymbol::Emoji('🔒'),
            ico::LOCK_KEY,
            p.amber,
        );
        text(
            ui,
            pos2(x - 4.375, y),
            Align2::RIGHT_CENTER,
            lang.pick("Lock Screen", "锁屏"),
            12.,
            color,
        );
        egui::Popup::menu(&lock).show(|ui| {
            ui.label(if cfg!(target_os = "macos") {
                lang.pick("Press ⌃⌘Q to lock your Mac.", "按 ⌃⌘Q 锁定 macOS 屏幕。")
            } else if cfg!(windows) {
                lang.pick(
                    "Press Win+L to lock Windows.",
                    "按 Win+L 锁定 Windows 屏幕。",
                )
            } else {
                lang.pick(
                    "Press Super+L on most desktops to lock the screen.",
                    "多数桌面环境可按 Super+L 锁定屏幕。",
                )
            });
        });
        x -= if english { 137. } else { 75. };
        if r.width() > 735. {
            let link = Rect::from_center_size(pos2(x - 65., y), vec2(138., 22.));
            let shown = link
                .with_min_x(link.left() + link_cut)
                .with_max_x(link.right() + 12.);
            let link = link.translate(vec2(link_cut, 0.));
            if hit(ui, shown, "WindTerm Issues")
                .on_hover_text(lang.pick(
                    "Report an issue with the original WindTerm",
                    "上游 WindTerm 问题跟踪",
                ))
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/kingToolbox/WindTerm/issues",
                ));
            }
            icons::color_symbol(
                ui,
                link.left_center() + vec2(15., if single_scale { -0.5 } else { 0. }),
                icons::ColorSymbol::Emoji('🐛'),
                ico::BUG,
                p.amber,
            );
            text(
                &sub_ui(ui, shown, "link"),
                link.right_center() - vec2(0., 0.5),
                Align2::RIGHT_CENTER,
                "WindTerm Issues",
                12.,
                if found.is_some() { color } else { p.accent },
            );
            x -= if english { 149. } else { 154. } - link_cut;
        }
        let shown = r.with_max_x(x + 6.);
        x = text(
            &sub_ui(ui, shown, "date"),
            pos2(x + date_cut, y - 0.5),
            Align2::RIGHT_CENTER,
            &date,
            12.,
            color,
        )
        .left()
            - 13.;
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if let Some(fields) = fields {
            for (n, field) in fields.into_iter().enumerate() {
                let width = field_width(ui, &field);
                if x - width < 65. {
                    break;
                }
                let button = Rect::from_min_max(pos2(x - width, y - 11.5), pos2(x, y + 11.5));
                text(
                    ui,
                    pos2(button.left() + (width - label_width(ui, &field)) / 2., y),
                    Align2::LEFT_CENTER,
                    field.trim_end(),
                    12.,
                    color,
                );
                let hit = hit(ui, button, &field);
                if n == 0
                    && let Some(tab) = self.desk.current(Group::Main)
                {
                    let menu = popup::below(&hit, (0., 0.));
                    if let Some(command) = popup::show(menu, p, || self.scheme_rows(tab.active)) {
                        *pending = Some(command);
                    }
                } else if hit
                    .on_hover_text(command::keys(
                        lang.pick("Terminal Settings    ⌘,", "终端设置    ⌘,"),
                    ))
                    .clicked()
                {
                    *pending = Some(Command::Settings);
                }
                x = button.left() - 6.;
            }
        }
    }
}
