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
            ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let mut empty = true;
                    for text in history
                        .list(scope)
                        .filter(|t| needle.is_empty() || t.to_lowercase().contains(&needle))
                    {
                        empty = false;
                        ui.horizontal(|ui| {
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
                                selected = Some(text.to_owned());
                                ui.close();
                            }
                            if ui
                                .small_button("×")
                                .on_hover_text(lang.pick("Delete this command", "删除这条命令"))
                                .clicked()
                            {
                                deletion = Some(Some(text.to_owned()));
                            }
                        });
                    }
                    if empty {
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
            ui.label(command::keys(lang.pick("⌘L edit · ⇧Enter newline · Esc back", "⌘L 编辑命令　⇧回车 换行　Esc 返回终端")));
            if next == self.cfg {
                return;
            }
            let persistence_changed = next.save_command_history != self.cfg.save_command_history;
            let mut saved = None;
            if persistence_changed && next.save_command_history {
                match History::open(self.path.as_deref()) {
                    Ok(history) => saved = Some(history),
                    Err(e) => return self.notify(e.text(lang)),
                }
            }
            if let Some(path) = &self.path {
                if let Err(e) = next.save_command_options(path, &self.cfg) {
                    return self.notify(e.text(lang));
                }
            } else {
                self.notify(lang.pick("This change applies to this window only", "本次更改仅在当前窗口生效"));
            }
            self.cfg = next;
            if persistence_changed {
                self.command_bar.saved = saved;
                for draft in self.command_bar.drafts.values_mut() {
                    draft.recall = None;
                }
            }
        });
    }
}
