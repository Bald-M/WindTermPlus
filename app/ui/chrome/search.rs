use super::*;

impl TerminalApp {
    pub(super) fn searchbar(&mut self, ui: &mut Ui, p: Palette, r: Rect) {
        let lang = self.cfg.language;
        let Some(search) = &mut self.find else { return };
        let ui = &mut sub_ui(ui, r, "find");
        rule(ui, p, Rect::from_min_size(r.min, vec2(r.width(), 1.)));
        let y = r.center().y;
        text(
            ui,
            pos2(r.left() + 10., y),
            Align2::LEFT_CENTER,
            lang.pick("Find:", "查找:(F)"),
            12.,
            p.text,
        );
        let field = Rect::from_min_max(
            pos2(r.left() + 67., y - 12.),
            pos2(r.right() - 284., y + 12.),
        );
        ui.painter().rect_filled(field, 0., p.field);
        let length = search.query.chars().count();
        let edit = egui::TextEdit::singleline(&mut search.query)
            .font(egui::FontId::monospace(12.))
            .char_limit(1024);
        let area = field.with_max_x(field.right() - 86.).shrink(6.);
        let area = line_edit::row(ui, area.x_range(), field.top() + 3.);
        let input = line_edit::show(ui, area, p.field, Search::editor_id(), length, edit);
        if search.focus {
            input.request_focus();
            search.focus = false;
        }
        ui.painter().rect_stroke(
            field,
            0.,
            egui::Stroke::new(1_f32, if input.has_focus() { p.focus() } else { p.line }),
            egui::StrokeKind::Inside,
        );
        let mut changed = input.changed();
        for (x, label, hint, flag) in [
            (
                70.,
                ".*",
                lang.pick("Regular Expression", "正则表达式"),
                &mut search.regex,
            ),
            (
                42.,
                "Aa",
                lang.pick("Match Case", "区分大小写"),
                &mut search.case_sensitive,
            ),
            (
                15.,
                "W",
                lang.pick("Whole Word", "全词匹配"),
                &mut search.word,
            ),
        ] {
            let button = Rect::from_center_size(field.right_center() - vec2(x, 0.), vec2(26., 20.));
            let response = hit(ui, button, hint);
            if *flag || response.hovered() {
                ui.painter()
                    .rect_filled(button, 0., if *flag { p.accent } else { p.line });
            }
            text(
                ui,
                button.center(),
                Align2::CENTER_CENTER,
                label,
                12.,
                if *flag { p.on_accent } else { p.text },
            );
            if response.on_hover_text(hint).clicked() {
                *flag = !*flag;
                changed = true;
            }
        }
        let mut action = |offset, label| {
            ui.place(
                Rect::from_center_size(
                    pos2(r.right() - offset, y),
                    vec2(if offset == 67. { 85. } else { 78. }, 23.),
                ),
                egui::Button::new(label).truncate(),
            )
            .clicked()
        };
        let prev = action(237., "<");
        let next = action(155., ">");
        let all = action(67., lang.pick("Find All", "查找全部(A)"));
        let close = tool(
            ui,
            p,
            pos2(r.right() - 10., y),
            ico::X,
            lang.pick("Close Find    Esc", "关闭查找    Esc"),
            11.,
        )
        .clicked();
        let (enter, shift, escape, step) = ui.input_mut(|i| {
            let alt = egui::Modifiers::ALT;
            let back = i.consume_key(alt | egui::Modifiers::SHIFT, Key::F3);
            (
                i.key_pressed(Key::Enter),
                i.modifiers.shift,
                i.key_pressed(Key::Escape),
                back.then_some(true)
                    .or_else(|| i.consume_key(alt, Key::F3).then_some(false)),
            )
        });
        if (changed && self.cfg.interface.incremental_search)
            || enter
            || prev
            || next
            || all
            || step.is_some()
        {
            let backwards = prev || step == Some(true) || (enter && shift);
            self.seek(backwards, prev || next || enter || step.is_some(), all);
            input.request_focus();
        }
        if close || escape {
            input.surrender_focus();
            self.find = None;
            ui.ctx().request_repaint();
        }
    }

    /// Run the current search in the active session.
    pub(in crate::ui) fn seek(&mut self, backwards: bool, next: bool, all: bool) {
        let Some(search) = &mut self.find else { return };
        let Some(session) = self
            .desk
            .active()
            .and_then(|pane| pane.session.as_ref().ok())
        else {
            return;
        };
        let mut pattern = if search.regex {
            search.query.clone()
        } else {
            regex::escape(&search.query)
        };
        if search.word {
            pattern = format!(r"(?-u:\b)(?:{pattern})(?-u:\b)");
        }
        // Override Alacritty's smart case when the query contains uppercase letters.
        let flags = if search.case_sensitive { "-i" } else { "i" };
        pattern = format!("(?{flags}:{pattern})");
        if search.query.is_empty() {
            pattern.clear();
        }
        let found = session.find_pattern(&pattern, backwards, next);
        search.miss = !search.query.is_empty() && !found;
        search.count = if all && found {
            Some(session.match_count(&pattern))
        } else {
            None
        };
    }
}
