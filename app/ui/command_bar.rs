mod history;
mod popups;

use super::{widgets::*, *};
use crate::language::UiError;
use egui::{
    FontId, Id, KeyboardShortcut, Modifiers, Rect, ScrollArea, TextEdit, Ui,
    text::{CCursor, CCursorRange},
    vec2,
};
pub(super) use history::Scope;
use history::{History, Limits};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Bar {
    drafts: BTreeMap<u64, Draft>,
    memory: History,
    saved: Option<History>,
    query: String,
    pub switch: Option<Command>,
}

/// The history to use from now on, if it changes at all.
pub(super) struct PreparedHistory(Option<Option<History>>);

#[derive(Default)]
struct Draft {
    text: String,
    recall: Option<(usize, String)>,
    composing: bool,
    height: f32,
}

pub(super) fn destination(id: u64, target: &Target, lang: crate::Language) -> String {
    let Target::Remote(protocol, server) = target else {
        return crate::language::local_format!(
            lang,
            "Pane {id} · {}",
            "窗格 {id} · {}",
            target.name()
        );
    };
    let mut name = format!("#{id} · {} ", protocol.label());
    if !server.user.is_empty() {
        name.push_str(&server.user);
        name.push('@');
    }
    if server.host.contains(':') && !server.host.starts_with('[') {
        name.push_str(&format!("[{}]", server.host));
    } else {
        name.push_str(&server.host);
    }
    if !server.port.is_empty() {
        name.push(':');
        name.push_str(&server.port);
    }
    name
}

pub(super) fn editor_id(id: u64) -> Id {
    Id::new(("command-editor", id))
}

impl Bar {
    // Apply pane switches after editing the current draft. A simultaneous
    // Return must not accidentally submit either pane's command.
    pub fn capture_switch(
        &mut self,
        ctx: &Context,
        id: Option<u64>,
        raw: &mut egui::RawInput,
        cfg: &Settings,
    ) {
        if !id.is_some_and(|id| ctx.memory(|m| m.has_focus(editor_id(id)))) {
            return;
        }
        shortcuts::filter_editor(&mut raw.events, |e| {
            if let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = e
                && !shortcuts::Chord::event(*key, *modifiers).editor_key()
                && let Some(cmd @ (Command::Cycle(_) | Command::Select(_) | Command::NextPane)) =
                    cfg.shortcut(*key, *modifiers)
            {
                self.switch = Some(cmd);
                return false;
            }
            true
        });
        if self.switch.is_some() {
            raw.events.retain(|e| {
                !matches!(
                    e,
                    Event::Key {
                        key: Key::Enter,
                        ..
                    }
                )
            });
        }
    }

    /// Switch between the history of this window and the saved one.
    fn store(&mut self, saved: Option<History>) {
        self.saved = saved;
        for draft in self.drafts.values_mut() {
            draft.recall = None;
        }
    }

    pub fn retain_panes(&mut self, ctx: &Context, desk: &Workspace) {
        self.drafts.retain(|id, _| {
            if desk.panes.contains_key(id) {
                return true;
            }
            // TextEdit keeps full-text undo snapshots outside our draft.
            ctx.data_mut(|data| data.remove::<egui::text_edit::TextEditState>(editor_id(*id)));
            false
        });
    }

    pub fn height(&self, active: Option<u64>) -> f32 {
        active
            .and_then(|id| self.drafts.get(&id))
            .map_or(28., |d| (d.height + 10.).clamp(28., 100.))
    }

    pub fn commands<'a>(&'a self, scope: &'a Scope) -> impl Iterator<Item = &'a str> {
        self.saved.as_ref().unwrap_or(&self.memory).list(scope)
    }

    fn history(&mut self) -> &mut History {
        self.saved.as_mut().unwrap_or(&mut self.memory)
    }
}

fn normalize_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl Draft {
    fn move_to_end(&self, ctx: &Context, editor: Id) {
        let mut state = TextEdit::load_state(ctx, editor).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::one(CCursor::new(
                self.text.chars().count(),
            ))));
        state.store(ctx, editor);
    }

    fn navigate(&mut self, key: Key, history: &History, scope: &Scope) {
        if key == Key::ArrowUp {
            let index = self.recall.as_ref().map_or(0, |(index, _)| index + 1);
            if let Some(text) = history.list(scope).nth(index) {
                self.recall.get_or_insert_with(|| (0, self.text.clone())).0 = index;
                self.text = text.into();
            }
        } else if let Some((index, original)) = self.recall.take() {
            if let Some(previous) = index.checked_sub(1)
                && let Some(text) = history.list(scope).nth(previous)
            {
                self.recall = Some((previous, original));
                self.text = text.into();
            } else {
                self.text = original;
            }
        }
    }

    fn editor_keys(&mut self, ctx: &Context, editor: Id, history: &History, scope: &Scope) -> bool {
        let mut submit = false;
        let mut navigated = false;
        let mut pending_edit = false;
        let mut ambiguous = false;
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                if !matches!(
                    e,
                    Event::Paste(_)
                        | Event::Text(_)
                        | Event::Cut
                        | Event::Key { pressed: true, .. }
                        | Event::Ime(_)
                ) {
                    return true;
                }
                // Only a final unmodified Enter can submit the resulting text.
                submit = false;
                if let Event::Key { key, modifiers, .. } = e
                    && modifiers.is_none()
                {
                    if *key == Key::Enter {
                        submit = true;
                        return false;
                    }
                    if matches!(key, Key::ArrowUp | Key::ArrowDown)
                        && (self.recall.is_some() || !self.text.contains(['\n', '\r']))
                    {
                        // TextEdit applies the remaining edits later. Recalling history
                        // ahead of them could splice a paste into an unrelated command.
                        if pending_edit {
                            ambiguous = true;
                        } else {
                            self.navigate(*key, history, scope);
                            navigated = true;
                        }
                        return false;
                    }
                }
                pending_edit = true;
                true
            })
        });
        if navigated {
            self.move_to_end(ctx, editor);
        }
        submit && !ambiguous
    }

    fn editor(
        &mut self,
        ui: &mut Ui,
        id: u64,
        history: &History,
        scope: &Scope,
        enabled: bool,
    ) -> bool {
        let editor = editor_id(id);
        let focused = ui.memory(|m| m.has_focus(editor));
        // The Enter that accepts a candidate must never execute the composition.
        let mut submit = false;
        let mut ime = self.composing;
        if focused {
            let mut arrow = false;
            ui.input(|i| {
                for event in &i.events {
                    match event {
                        Event::Key {
                            key: Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                            pressed: true,
                            ..
                        } => arrow = true,
                        Event::Key {
                            key: Key::Tab,
                            pressed: true,
                            ..
                        } => arrow = false,
                        Event::Ime(ImeEvent::Preedit(s)) => {
                            self.composing = !s.is_empty();
                            ime |= self.composing;
                        }
                        Event::Ime(ImeEvent::Commit(_) | ImeEvent::Disabled) => {
                            self.composing = false;
                            ime = true;
                        }
                        _ => (),
                    }
                }
            });
            // On the first frame after request_focus, egui has already queued
            // arrow navigation before TextEdit installs its own focus filter.
            if arrow {
                ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            }
            if enabled && !ime {
                submit = self.editor_keys(ui.ctx(), editor, history, scope);
            }
        } else {
            self.composing = false;
        }
        let output = TextEdit::multiline(&mut self.text)
            .id(editor)
            .hint_text(
                crate::Language::current(ui.ctx())
                    .pick("Type a command, Enter to run", "输入命令，回车执行"),
            )
            .font(FontId::monospace(13.))
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .frame(false)
            .margin(0)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .show(ui);
        // egui keeps the previous modal layer for one pass after confirmation.
        // Reclaim focus after creating the widget on that pass.
        if enabled && focused && ui.memory(|m| m.top_modal_layer().is_some()) {
            output.response.request_focus();
        }
        if output.response.changed() {
            self.recall = None;
            if self.text.contains('\r') {
                self.text = normalize_lines(&self.text);
            }
        }
        let height = output.galley.size().y;
        if self.height != height {
            self.height = height;
            ui.ctx().request_repaint();
        }
        submit && output.response.has_focus()
    }
}

impl TerminalApp {
    fn open_history(&self) -> Result<History, UiError> {
        History::open(self.path.as_deref())
    }

    /// Open the saved history before settings that depend on it are written. The
    /// result is passed to `switch_history` once they are.
    pub(super) fn prepare_history(&self, next: &Settings) -> Result<PreparedHistory, UiError> {
        if next.save_command_history == self.cfg.save_command_history {
            return Ok(PreparedHistory(None));
        }
        let saved = next
            .save_command_history
            .then(|| self.open_history())
            .transpose()?;
        Ok(PreparedHistory(Some(saved)))
    }

    pub(super) fn switch_history(&mut self, prepared: PreparedHistory, next: &Settings) {
        if let Some(saved) = prepared.0 {
            self.command_bar.store(saved);
        }
        self.trim_history((&next.interface).into());
    }

    fn trim_history(&mut self, limits: Limits) {
        if let Err(e) = self.command_bar.history().trim(limits) {
            self.notify(e.text(self.cfg.language));
        }
    }

    /// Whether any command is saved on this computer.
    pub(super) fn saved_commands(&self) -> bool {
        match &self.command_bar.saved {
            Some(history) => !history.is_empty(),
            // Commands stay in the file when saving is turned off.
            None => self.path.as_deref().is_some_and(History::exists),
        }
    }

    pub(super) fn clear_saved_commands(&mut self) -> Result<(), UiError> {
        match &mut self.command_bar.saved {
            Some(history) => history.clear(),
            None => self.open_history()?.clear(),
        }
    }

    pub(super) fn load_command_history(&mut self) {
        if self.cfg.save_command_history {
            match self.open_history() {
                Ok(history) => {
                    self.command_bar.saved = Some(history);
                    self.trim_history((&self.cfg.interface).into());
                }
                Err(e) => {
                    self.cfg.save_command_history = false;
                    let lang = self.cfg.language;
                    self.notify(crate::language::local_format!(
                        lang,
                        "{}. Using in-memory history",
                        "{}，改用内存历史",
                        e.text(lang)
                    ));
                }
            }
        }
    }

    pub(super) fn edit_command(&mut self, ctx: &Context, paste: Option<&str>) {
        let Some(id) = self.desk.active_id().filter(|_| self.terminal_visible()) else {
            return self.notify(
                self.cfg
                    .language
                    .pick("Select a visible terminal first", "请先选择可见的终端"),
            );
        };
        self.find = None;
        self.docks.layout.quick = true;
        let editor = editor_id(id);
        if TextEdit::load_state(ctx, editor).is_none() {
            egui::text_edit::TextEditState::default().store(ctx, editor);
        }
        if let Some(text) = paste {
            let draft = self.command_bar.drafts.entry(id).or_default();
            draft.text.push_str(&normalize_lines(text));
            draft.recall = None;
            draft.move_to_end(ctx, editor);
        }
        ctx.memory_mut(|m| m.request_focus(editor));
        ctx.request_repaint();
    }

    fn request_command(&mut self, ctx: &Context, id: u64) {
        let text = &self.command_bar.drafts[&id].text;
        if text.trim().is_empty() {
            return;
        }
        if text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return self.notify(self.cfg.language.pick(
                "The command contains invisible control characters. Remove them first",
                "命令含有不可见的控制字符，请清除后再执行",
            ));
        }
        let text = text.clone();
        if command::review_paste(&text) {
            self.dialog = Some(Dialog::Execute { id, text });
        } else {
            self.execute_command(ctx, id, &text);
        }
    }

    pub(super) fn execute_command(&mut self, ctx: &Context, id: u64, text: &str) {
        if self.desk.active_id() != Some(id)
            || !self.terminal_visible()
            || self.sender.running()
            || !self
                .command_bar
                .drafts
                .get(&id)
                .is_some_and(|d| d.text == text)
        {
            return self.notify(self.cfg.language.pick(
                "The target or draft changed. Review it and run again",
                "目标或草稿已变化，请重新核对后执行",
            ));
        }
        let pane = &self.desk.panes[&id];
        let Ok(session) = &pane.session else {
            return self.notify(self.cfg.language.pick(
                "Session unavailable. The draft was kept",
                "会话不可用，已保留草稿",
            ));
        };
        if !session.send_command(text) {
            return self.notify(self.cfg.language.pick(
                "Session disconnected. The draft was kept",
                "会话已断开，已保留草稿",
            ));
        }
        if !self.cfg.private_commands
            && let Err(e) = self.command_bar.history().record(
                Scope::from(&pane.target),
                text.into(),
                (&self.cfg.interface).into(),
            )
        {
            self.notify(e.text(self.cfg.language));
        }
        self.command_bar.drafts.remove(&id);
        let editor = editor_id(id);
        // Discard the submitted text's undo stack while keeping the next frame
        // routed to the editor (TerminalApp::editing checks for its state).
        egui::text_edit::TextEditState::default().store(ctx, editor);
        ctx.memory_mut(|m| m.request_focus(editor));
        ctx.request_repaint();
    }

    pub(super) fn command_bar(&mut self, ui: &mut Ui, p: Palette, rect: Rect) {
        let lang = self.cfg.language;
        let Some(id) = self.desk.active_id().filter(|_| self.terminal_visible()) else {
            return clipped(
                ui,
                rect,
                lang.pick(
                    "Select a terminal to edit commands here",
                    "选择终端后可在此编辑命令",
                ),
                12.,
                p.muted,
            );
        };
        let pane = &self.desk.panes[&id];
        let live = pane.live();
        let scope = Scope::from(&pane.target);
        let name = destination(id, &pane.target, lang);
        let target = rect.with_max_x(rect.left() + (rect.width() * 0.16).min(150.));
        let status = if !live {
            lang.pick("Disconnected", "已断开")
        } else if self.cfg.private_commands {
            lang.pick("Private", "隐私")
        } else {
            ""
        };
        let label = if status.is_empty() {
            name
        } else {
            format!("{status} · {name}")
        };
        clipped(
            ui,
            target,
            &label,
            12.,
            if status.is_empty() { p.text } else { p.amber },
        );
        ui.interact(target, Id::new("command-target"), egui::Sense::hover())
            .on_hover_text(&label);

        // English labels need wider buttons.
        let (wide, history_x, options_x) = if lang == crate::Language::English {
            (64., 155.5, 87.5)
        } else {
            (49., 133., 80.)
        };
        let field = Rect::from_min_max(
            target.right_top() + vec2(5., 3.),
            rect.max - vec2(history_x + wide / 2. + 5.5, 3.),
        );
        ui.painter().rect_filled(field, 3., p.field);
        let enabled = self.dialog.is_none()
            && self.find.is_none()
            && self.command_bar.switch.is_none()
            && !egui::Popup::is_any_open(ui.ctx());
        let bar = &mut self.command_bar;
        let draft = bar.drafts.entry(id).or_default();
        let editor = &mut sub_ui(ui, field.shrink2(vec2(6., 2.)), ("command-scroll", id));
        let enter = ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(editor, |ui| {
                draft.editor(
                    ui,
                    id,
                    bar.saved.as_ref().unwrap_or(&bar.memory),
                    &scope,
                    enabled,
                )
            })
            .inner;
        let focused = ui.memory(|m| m.has_focus(editor_id(id)));
        if focused && self.find.as_ref().is_some_and(|f| !f.focus) {
            self.find = None;
        }
        ui.painter().rect_stroke(
            field,
            3.,
            egui::Stroke::new(1_f32, if focused { p.accent } else { p.line }),
            egui::StrokeKind::Inside,
        );
        let can_send =
            live && !self.sender.running() && !draft.composing && !draft.text.trim().is_empty();
        let button = |offset, width| {
            Rect::from_center_size(rect.right_center() - vec2(offset, 0.), vec2(width, 22.))
        };
        let history = ui.place(
            button(history_x, wide),
            egui::Button::new(lang.pick("History", "历史")),
        );
        let options = ui.place(
            button(options_x, wide),
            egui::Button::new(lang.pick("Options", "选项")),
        );
        let execute = ui.place(
            button(27., 49.),
            egui::Button::new(
                egui::RichText::new(lang.pick("Run", "执行")).color(if can_send {
                    p.on_accent
                } else {
                    p.muted
                }),
            )
            .fill(if can_send { p.accent } else { p.panel }),
        );
        self.history_popup(&history, id, &scope, &label);
        self.command_options(&options);
        if enabled && (enter || execute.clicked()) {
            if can_send {
                self.request_command(ui.ctx(), id);
            } else if !live {
                self.notify(self.cfg.language.pick(
                    "Session disconnected. The draft was kept",
                    "会话已断开，已保留草稿",
                ));
            } else if self.sender.running() {
                self.notify(
                    self.cfg
                        .language
                        .pick("Stop the current send first", "请先停止批量发送"),
                );
            }
        }
    }
}
