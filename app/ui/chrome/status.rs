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
        } else if main.is_some_and(|v| !v.live()) {
            (lang.pick("Disconnected", "已断开"), p.amber)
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
        let english = lang == crate::Language::English;
        let mut x = r.right() - 20.;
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
            if hit(ui, link, "WindTerm Issues")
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
                ui,
                link.right_center() - vec2(0., 0.5),
                Align2::RIGHT_CENTER,
                "WindTerm Issues",
                12.,
                if found.is_some() { color } else { p.accent },
            );
            x -= if english { 149. } else { 154. };
        }
        let date = chrono::Local::now().format("%Y/%-m/%-d %H:%M").to_string();
        x = text(
            ui,
            pos2(x, y - 0.5),
            Align2::RIGHT_CENTER,
            &date,
            12.,
            color,
        )
        .left()
            - 24.;
        ui.ctx().request_repaint_after(Duration::from_secs(2));
        if let Some(pane) = main
            && let Ok(session) = &pane.session
        {
            let (row, col) = session.lines.cursor;
            let sz = session.size;
            let system = if matches!(pane.target, Target::Local(..)) {
                std::env::consts::OS
            } else {
                pane.target.kind(lang)
            };
            let fields = [
                system.into(),
                crate::language::local_format!(lang, "Ln {row}  Ch {col}", "行 {row}  字符 {col}"),
                crate::language::local_format!(
                    lang,
                    "Window {}×{}",
                    "窗口 {}×{}",
                    sz.num_lines,
                    sz.num_cols
                ),
                lang.pick("Remote Mode", "远程模式").into(),
            ];
            for field in fields {
                if x < 130. {
                    break;
                }
                let label = text(ui, pos2(x, y), Align2::RIGHT_CENTER, &field, 12., color);
                if hit(ui, label, &field)
                    .on_hover_text(command::keys(
                        lang.pick("Terminal Settings    ⌘,", "终端设置    ⌘,"),
                    ))
                    .clicked()
                {
                    *pending = Some(Command::Settings);
                }
                x = label.left() - 26.;
            }
        }
    }
}
