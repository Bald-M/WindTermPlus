use super::*;
use egui::{Button, Popup, PopupCloseBehavior, RectAlign, Response, RichText};

fn popup(button: &Response) -> Popup<'_> {
    Popup::from_toggle_button_response(button)
        .align(RectAlign::TOP_END)
        .align_alternatives(&[])
        .gap(4.)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
}

impl TerminalApp {
    pub(super) fn history_popup(&mut self, button: &Response, id: u64, scope: &Scope, label: &str) {
        let lang = self.cfg.language;
        let bar = &mut self.command_bar;
        if button.clicked() {
            bar.query.clear();
        }
        let mut selected = None;
        let mut deletion = None;
        popup(button).id(button.id.with(id)).show(|ui| {
            ui.set_width((ui.ctx().content_rect().width() - 216.).clamp(280., 560.));
            ui.horizontal(|ui| {
                ui.strong(lang.pick("Command History", "命令历史"));
                ui.add(egui::Label::new(label).truncate());
            });
            let filter = ui.add(
                TextEdit::singleline(&mut bar.query)
                    .font(egui::FontId::monospace(12.))
                    .hint_text(lang.pick("Search history", "搜索历史命令"))
                    .desired_width(f32::INFINITY),
            );
            if button.clicked() {
                filter.request_focus();
            }
            let needle = bar.query.trim().to_lowercase();
            let history = bar.history();
            let height = (ui.ctx().content_rect().height() * 0.36).min(260.);
            let found: Vec<_> = history
                .list(scope)
                .filter(|t| needle.is_empty() || t.to_lowercase().contains(&needle))
                .collect();
            let row = ui.spacing().interact_size.y.max(23.);
            // Only lay out the rows in view. The history can hold many thousands.
            ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show_rows(ui, row, found.len().max(1), |ui, rows| {
                    for text in found.get(rows).unwrap_or_default() {
                        ui.horizontal(|ui| {
                            ui.set_height(row);
                            let preview = text.replace("\r\n", "\n").replace(['\r', '\n'], " ↵ ");
                            let size = vec2(ui.available_width() - 32., 23.);
                            let item =
                                Button::selectable(false, RichText::new(preview).monospace())
                                    .min_size(size)
                                    .truncate();
                            if ui
                                .allocate_ui_with_layout(
                                    size,
                                    egui::Layout::left_to_right(egui::Align::Center)
                                        .with_main_align(egui::Align::Min),
                                    |ui| ui.add(item),
                                )
                                .inner
                                .on_hover_text(lang.pick(
                                    "Copy to the input for editing",
                                    "填入输入框，编辑后再执行",
                                ))
                                .clicked()
                            {
                                selected = Some((*text).to_owned());
                                ui.close();
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text(lang.pick("Delete this command", "删除这条命令"))
                                .clicked()
                            {
                                deletion = Some(Some((*text).to_owned()));
                            }
                        });
                    }
                    if found.is_empty() {
                        ui.weak(if needle.is_empty() {
                            lang.pick("No command history", "暂无命令历史")
                        } else {
                            lang.pick("No matching commands", "没有匹配的命令")
                        });
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                let any = history.list(scope).next().is_some();
                if ui
                    .add_enabled(
                        any,
                        Button::new(lang.pick("Clear This History", "清空当前历史")),
                    )
                    .clicked()
                {
                    deletion = Some(None);
                }
                ui.weak(if self.cfg.save_command_history {
                    lang.pick("Plain text on disk", "本机明文")
                } else {
                    lang.pick("This window only", "仅本次窗口")
                });
            });
        });
        if let Some(text) = selected {
            let draft = bar.drafts.entry(id).or_default();
            draft.text = text;
            draft.recall = None;
            let editor = editor_id(id);
            draft.move_to_end(&button.ctx, editor);
            button.ctx.memory_mut(|m| m.request_focus(editor));
        }
        if let Some(text) = deletion
            && let Err(e) = bar.history().remove(scope, text.as_deref())
        {
            self.notify(e.text(lang));
        }
    }

    pub(super) fn command_options(&mut self, button: &Response) {
        let lang = self.cfg.language;
        popup(button).show(|ui| {
            ui.set_width(280.);
            let mut next = self.cfg.clone();
            ui.checkbox(&mut next.paste_to_command_bar, lang.pick("Paste into the command input first", "终端粘贴先进入输入框"));
            ui.checkbox(&mut next.private_commands, lang.pick("Private mode (do not record)", "隐私模式（不记录新命令）"));
            ui.separator();
            ui.strong(lang.pick("Command history storage", "命令历史位置"));
            ui.radio_value(&mut next.save_command_history, false, lang.pick("This window only", "仅本次窗口"));
            ui.add_enabled_ui(self.path.is_some(), |ui| {
                ui.radio_value(&mut next.save_command_history, true, lang.pick("Save on this computer (plain text)", "保存到本机（明文）"));
            });
            ui.weak(lang.pick("The two histories are separate. Switching does not move or delete records. Never type passwords or tokens in the input.", "两处历史独立，切换不会迁移或删除旧记录。请勿在输入框中填写密码或令牌。"));
            ui.separator();
            let mut label = String::new();
            if let Some(chord) = self.cfg.binding(Command::FocusCommandBar) {
                label = crate::language::local_format!(lang, "{} edit · ", "{} 编辑命令　", chord.label());
            }
            label.push_str(&command::keys(lang.pick("⇧Enter newline · Esc back", "⇧回车 换行　Esc 返回终端")));
            ui.label(label);
            if next == self.cfg {
                return;
            }
            if let Some(path) = &self.path
                && let Err(e) = Settings::create(path)
            {
                return self.notify(e.text(lang));
            }
            if let Err(e) = self.save(&button.ctx, next) {
                self.notify(e);
            }
        });
    }
}
