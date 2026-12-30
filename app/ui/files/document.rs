//! A remote text file in a window. The space bar opens it read-only.
use super::{
    completion::{Completion, byte},
    rewrite::{Action, Rewrite},
    *,
};
use crate::Language;
use dialogs::{caption, warning};
use egui::{TextEdit, text::CCursorRange};
use std::io;

/// Larger files are shown in part and cannot be edited.
const LIMIT: usize = 512 * 1024;

struct Text {
    content: String,
    /// All lines ended in CRLF. The editor only handles LF.
    crlf: bool,
    truncated: bool,
}

impl Text {
    /// None if the file is not UTF-8 text.
    fn decode(mut bytes: Vec<u8>) -> Option<Self> {
        let truncated = bytes.len() > LIMIT;
        if truncated {
            bytes.truncate(LIMIT);
            // The limit can split the last character.
            if let Err(e) = std::str::from_utf8(&bytes)
                && e.error_len().is_none()
            {
                bytes.truncate(e.valid_up_to());
            }
        }
        let mut content = String::from_utf8(bytes).ok()?;
        if content.contains('\0') {
            return None;
        }
        let pairs = content.matches("\r\n").count();
        let crlf = pairs > 0 && pairs == content.matches('\n').count();
        if crlf {
            content = content.replace("\r\n", "\n");
        }
        Some(Self {
            content,
            crlf,
            truncated,
        })
    }

    fn encode(&self, content: &str) -> Vec<u8> {
        if self.crlf {
            content.replace('\n', "\r\n").into_bytes()
        } else {
            content.as_bytes().to_vec()
        }
    }
}

struct Saving {
    result: mpsc::Receiver<io::Result<bool>>,
    content: String,
}

pub(in crate::ui) struct Document {
    socket: PathBuf,
    directory: PathBuf,
    path: PathBuf,
    edit: bool,
    loading: Option<mpsc::Receiver<io::Result<Vec<u8>>>>,
    /// The content on the server, once it is loaded.
    saved: Option<Text>,
    content: String,
    /// None for plain text.
    highlight: Option<highlight::Highlight>,
    saving: Option<Saving>,
    /// The file changed on the server. Saving again replaces it.
    overwrite: bool,
    /// The user tried to close the window with unsaved changes.
    confirm: bool,
    discard: bool,
    done: bool,
    error: String,
    completion: Completion,
    rewrite: Option<Rewrite>,
    /// The native menu took the shortcut that asks the model.
    pub(in crate::ui) ask: bool,
    /// The assistant used the Escape that is still held down.
    escaping: bool,
    /// Enter was pressed in the request.
    submit: bool,
    /// An input method is composing text.
    composing: bool,
}

impl Document {
    pub(super) fn new(ctx: &Context, files: &Files, path: PathBuf, edit: bool) -> Self {
        let socket = files.socket.clone().expect("remote file requires SFTP");
        // Undo must not bring back the text of the previous file.
        TextEdit::store_state(ctx, Self::editor_id(), Default::default());
        let source = path.clone();
        let loading = form::start(ctx, &socket, move |socket| {
            remote::channel(socket, move |s| s.read(&source, LIMIT + 1))
        });
        Self {
            socket,
            directory: files.directory.clone(),
            path,
            edit,
            loading: Some(loading),
            saved: None,
            content: String::new(),
            highlight: None,
            saving: None,
            overwrite: false,
            confirm: false,
            discard: false,
            done: false,
            error: String::new(),
            completion: Completion::default(),
            rewrite: None,
            ask: false,
            escaping: false,
            submit: false,
            composing: false,
        }
    }

    #[cfg(test)]
    pub(in crate::ui) fn sample(
        ctx: &Context,
        path: &str,
    ) -> (Self, mpsc::Sender<io::Result<Vec<u8>>>) {
        let files = Files {
            socket: Some("unused".into()),
            ..Default::default()
        };
        let mut doc = Self::new(ctx, &files, path.into(), true);
        let (tx, rx) = mpsc::channel();
        doc.loading = Some(rx);
        (doc, tx)
    }

    #[cfg(test)]
    pub(in crate::ui) fn content(&self) -> (&str, Option<&str>) {
        (&self.content, self.completion.ghost())
    }

    fn editor_id() -> egui::Id {
        egui::Id::new("remote-file-content")
    }

    pub(in crate::ui) fn title(&self, lang: Language) -> &'static str {
        if self.edit {
            lang.pick("Edit File", "编辑文件")
        } else {
            lang.pick("Preview", "预览")
        }
    }

    fn dirty(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|saved| saved.content != self.content)
    }

    /// Whether the window has to stay open. Asks about unsaved changes.
    pub(in crate::ui) fn hold(&mut self) -> bool {
        if self.saving.is_some() {
            return true;
        }
        self.confirm = self.dirty() && !self.discard;
        self.confirm
    }

    fn save(&mut self, ctx: &Context) {
        let Some(saved) = &self.saved else { return };
        let path = self.path.clone();
        let expected = (!self.overwrite).then(|| saved.encode(&saved.content));
        let bytes = saved.encode(&self.content);
        self.error.clear();
        self.confirm = false;
        // Typing continues after a click on the button.
        ctx.memory_mut(|m| m.request_focus(Self::editor_id()));
        self.saving = Some(Saving {
            content: self.content.clone(),
            result: form::start(ctx, &self.socket, move |socket| {
                remote::channel(socket, move |s| {
                    s.replace(&path, expected.as_deref(), &bytes)
                })
            }),
        });
    }

    fn poll(&mut self, ctx: &Context, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        if let Some(rx) = &self.loading {
            let result = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(io::ErrorKind::BrokenPipe.into()),
                Ok(result) => result,
            };
            self.loading = None;
            match result.map(Text::decode) {
                Ok(Some(text)) => {
                    self.content.clone_from(&text.content);
                    let dark = ctx.style().visuals.dark_mode;
                    self.highlight = highlight::Highlight::new(&self.path, &self.content, dark);
                    self.saved = Some(text);
                    ctx.memory_mut(|m| m.request_focus(Self::editor_id()));
                }
                Ok(None) => {
                    self.error = lang
                        .pick(
                            "This is not a UTF-8 text file. Download it to open it.",
                            "这不是 UTF-8 文本文件，请下载后打开。",
                        )
                        .into()
                }
                Err(e) => self.error = failure(lang, e),
            }
        }
        if let Some(saving) = &self.saving {
            let result = match saving.result.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(io::ErrorKind::BrokenPipe.into()),
                Ok(result) => result,
            };
            let content = self.saving.take().unwrap().content;
            match result {
                Ok(true) => {
                    self.saved.as_mut().unwrap().content = content;
                    self.overwrite = false;
                    self.done = true;
                    // Show the new size and time in the file list.
                    if app.files.socket.as_ref() == Some(&self.socket)
                        && app.files.directory == self.directory
                    {
                        app.files.visit(ctx, self.directory.clone());
                    }
                }
                Ok(false) => {
                    self.overwrite = true;
                    self.error = lang
                        .pick(
                            "The file changed on the server and was not saved. Save again to overwrite it.",
                            "服务器上的文件已被修改，尚未保存。再次保存将覆盖它。",
                        )
                        .into();
                }
                Err(e) => self.error = failure(lang, e),
            }
        }
    }

    /// Change the text like an edit of the user, so it can be undone.
    fn replace(&mut self, ctx: &Context, range: std::ops::Range<usize>, text: &str) {
        let id = Self::editor_id();
        let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
        let mut undoer = state.undoer();
        let cursor = state.cursor.char_range().unwrap_or_default();
        undoer.add_undo(&(cursor, self.content.clone()));
        state.set_undoer(undoer);
        self.content.replace_range(range.clone(), text);
        let end = self.content[..range.start + text.len()].chars().count();
        let end = CCursorRange::one(egui::text::CCursor::new(end));
        state.cursor.set_char_range(Some(end));
        state.store(ctx, id);
        self.completion
            .observe(&self.content, Some(end), true, Instant::now());
        self.done = false;
        self.confirm = false;
    }

    /// The selection of the editor in bytes.
    fn selection(&self, ctx: &Context) -> std::ops::Range<usize> {
        let state = TextEdit::load_state(ctx, Self::editor_id());
        let range = state.and_then(|s| s.cursor.char_range());
        let range = range.unwrap_or_default().as_sorted_char_range();
        byte(&self.content, range.start)..byte(&self.content, range.end)
    }

    fn act(&mut self, ctx: &Context, app: &TerminalApp, action: Action) {
        let Some(rewrite) = &mut self.rewrite else {
            return;
        };
        match action {
            Action::Submit => return rewrite.submit(ctx, app, &self.path, &self.content),
            Action::Edit => return rewrite.edit_request(ctx),
            Action::Apply => {
                let rewrite = self.rewrite.take().unwrap();
                if let Some((range, text)) = rewrite.result(&self.content) {
                    self.replace(ctx, range, &text);
                    // The next suggestion waits for the user to type.
                    self.completion.cancel();
                }
            }
            Action::Close => self.rewrite = None,
        }
        ctx.memory_mut(|m| m.request_focus(Self::editor_id()));
    }

    /// Take the keys of the assistant before the text fields and the window see
    /// them. Returns whether the text changed.
    fn keys(&mut self, ctx: &Context, app: &TerminalApp) -> bool {
        // Escape that is held down acts once. egui may miss a release after a
        // window closes, so its own mark for repeated keys is not enough.
        let held = ctx.input_mut(|i| {
            let count = i.events.len();
            i.events.retain(|e| match e {
                Event::Key {
                    key: Key::Escape,
                    pressed,
                    repeat,
                    ..
                } => {
                    self.escaping &= *pressed && *repeat;
                    !self.escaping
                }
                _ => true,
            });
            i.events.len() < count
        });
        if held && self.rewrite.is_none() {
            // egui already took the focus away for this key.
            ctx.memory_mut(|m| m.request_focus(Self::editor_id()));
        }
        let mut composing = self.composing;
        let mut typed = false;
        ctx.input(|i| {
            for event in &i.events {
                match event {
                    Event::Ime(ImeEvent::Preedit(text)) => {
                        self.composing = !text.is_empty();
                        composing |= self.composing;
                    }
                    Event::Ime(ImeEvent::Commit(_) | ImeEvent::Disabled) => {
                        self.composing = false;
                        composing = true;
                    }
                    Event::Text(_) | Event::Paste(_) => typed = true,
                    _ => {}
                }
            }
        });
        let mut ask = std::mem::take(&mut self.ask);
        ask |= ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K));
        if ask && self.saving.is_none() {
            self.completion.cancel();
            if self.rewrite.is_none() {
                let range = rewrite::lines(&self.content, self.selection(ctx));
                self.rewrite = Some(Rewrite::new(range));
            }
            if self.rewrite.as_ref().is_some_and(Rewrite::asking) {
                ctx.memory_mut(|m| m.request_focus(rewrite::request_id()));
            }
            return false;
        }
        if composing {
            return false;
        }
        let press = |wanted: Key| {
            ctx.input_mut(|i| {
                let at = i.events.iter().position(|e| {
                    matches!(e, Event::Key { key, pressed: true, repeat, modifiers, .. }
                        if *key == wanted
                            && modifiers.is_none()
                            && (!repeat || wanted == Key::Escape))
                })?;
                Some(i.events.remove(at))
            })
            .is_some()
        };
        if let Some(rewrite) = &self.rewrite {
            let action = if press(Key::Escape) {
                self.escaping = true;
                Action::Close
            } else if rewrite.ready() && press(Key::Enter) {
                Action::Apply
            } else if rewrite.asking()
                && ctx.memory(|m| m.has_focus(rewrite::request_id()))
                && press(Key::Enter)
            {
                // Text from the same frame has not reached the field yet.
                self.submit = true;
                return false;
            } else {
                return false;
            };
            self.act(ctx, app, action);
            return action == Action::Apply;
        }
        if self.completion.ghost().is_some() {
            // egui already took the focus away for this key.
            if press(Key::Escape) {
                self.escaping = true;
                self.completion.cancel();
                ctx.memory_mut(|m| m.request_focus(Self::editor_id()));
            } else if !typed
                && press(Key::Tab)
                && let Some((at, text)) = self.completion.accept(&self.content)
            {
                self.replace(ctx, at..at, &text);
                return true;
            }
        }
        false
    }

    /// The switch for suggestions and the button that asks for a change.
    fn assistance(&mut self, ui: &mut Ui, p: Palette, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        let mut on = app.cfg.ai.editor_prediction;
        let hint = lang.pick(
            "Sends the code around the cursor to the AI service after each pause. Lines that look like credentials are hidden.",
            "每次停顿后，向 AI 服务发送光标附近的代码。疑似凭据的行会隐去。",
        );
        let label = lang.pick("AI suggestions", "AI 预测");
        if ui.checkbox(&mut on, label).on_hover_text(hint).changed() {
            let mut cfg = app.cfg.clone();
            cfg.ai.editor_prediction = on;
            self.error = app.save(ui.ctx(), cfg).err().unwrap_or_default();
            self.completion = Completion::default();
            ui.ctx().memory_mut(|m| m.request_focus(Self::editor_id()));
        }
        let keys = if cfg!(target_os = "macos") {
            "⌘K"
        } else {
            "Ctrl+K"
        };
        let label = format!("{}  {keys}", lang.pick("AI Edit", "AI 编辑"));
        if ui.button(label).clicked() {
            self.ask = true;
        }
        if on {
            if !app.cfg.ai.configured() {
                warning(
                    ui,
                    p,
                    lang.pick("Choose a model in Preferences", "请先在偏好设置中选择模型"),
                );
            } else if app.cfg.private_commands {
                caption(
                    ui,
                    p,
                    lang.pick("Paused in private mode", "隐私模式下已暂停"),
                );
            } else if crate::ai::code::private(&self.path) {
                caption(
                    ui,
                    p,
                    lang.pick("Off for this file", "此文件可能含密钥，不自动预测"),
                );
            } else if let Some(e) = &self.completion.error {
                warning(ui, p, &e.text(lang));
            }
        }
    }

    pub(in crate::ui) fn show(&mut self, ui: &mut Ui, p: Palette, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        self.poll(ui.ctx(), app);
        let path = self.path.to_string_lossy();
        ui.add(egui::Label::new(path.as_ref()).truncate())
            .on_hover_text(path.as_ref());
        let mut size = vec2(
            ui.available_width(),
            (ui.ctx().content_rect().height() - 190.).clamp(80., 480.),
        );
        if self.rewrite.is_some() {
            // The request takes its row from the editor, so the window stays in place.
            size.y -= 28.;
        }
        let truncated = self.saved.as_ref().is_some_and(|text| text.truncated);
        let edit = self.edit && !truncated;
        let assist = edit && self.saved.is_some() && app.cfg.ai.enabled;
        let reveal = assist && self.keys(ui.ctx(), app);
        let predict = assist
            && app.cfg.ai.editor_prediction
            && app.cfg.ai.configured()
            && !app.cfg.private_commands
            && !crate::ai::code::private(&self.path);
        if let Some(rewrite) = &mut self.rewrite {
            rewrite.poll(ui.ctx(), lang, &self.content);
        } else if predict {
            self.completion.poll();
        } else {
            self.completion.cancel();
        }
        let asking = self.rewrite.as_ref().is_none_or(Rewrite::asking);
        let font = egui::FontId::monospace(12.);
        let preview = self.rewrite.as_ref();
        if preview.is_some_and(|r| r.preview(ui, p, size, &font)) {
        } else if self.saved.is_some() {
            ScrollArea::vertical()
                .max_height(size.y)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let digits = (self.content.matches('\n').count() + 1).to_string().len();
                    let digit = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
                    // At least two digits, so short files keep a steady margin.
                    let gutter = (digits.max(2) as f32 * digit).ceil() + 16.;
                    let mut view = self.content.as_str();
                    let text = if edit && asking {
                        TextEdit::multiline(&mut self.content)
                    } else {
                        TextEdit::multiline(&mut view)
                    };
                    let mut highlight = self.highlight.as_mut();
                    let room = self.completion.room();
                    let ink = ui.visuals().text_color();
                    let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
                        let text = text.as_str();
                        let mut job = match &mut highlight {
                            Some(highlight) => highlight.layout(text, &font, ink),
                            None => egui::text::LayoutJob::simple(
                                text.to_owned(),
                                font.clone(),
                                ink,
                                width,
                            ),
                        };
                        job.wrap.max_width = width;
                        let galley = ui.fonts_mut(|f| f.layout_job(job));
                        match &room {
                            Some(room) => room.open(ui.ctx(), galley, &font),
                            None => galley,
                        }
                    };
                    let output = text
                        .id(Self::editor_id())
                        .code_editor()
                        .font(font.clone())
                        .layouter(&mut layouter)
                        .cursor_at_end(false)
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin {
                            left: gutter as i8,
                            ..egui::Margin::symmetric(4, 2)
                        })
                        .min_size(size)
                        .show(ui);
                    indent_guides(ui, p, &output, &font);
                    line_numbers(ui, p, &output, font.clone());
                    let selection = asking.then(|| self.selection(ui.ctx()));
                    if let Some(rewrite) = &mut self.rewrite {
                        if let Some(selection) = selection {
                            rewrite.range = rewrite::lines(&self.content, selection);
                        }
                        mark_lines(ui, p, &output, &self.content, rewrite.range.clone());
                    } else if predict && !self.composing {
                        let changed = output.response.changed();
                        let now = Instant::now();
                        self.completion
                            .observe(&self.content, output.cursor_range, changed, now);
                        if changed && self.completion.ghost().is_some() {
                            // The rows below were laid out without the room for it.
                            ui.ctx().request_discard("code suggestion");
                        }
                        self.completion.paint(ui, p, &output, &font);
                    }
                    if reveal && let Some(range) = output.cursor_range {
                        let cursor = output.galley.pos_from_cursor(range.primary);
                        ui.scroll_to_rect(cursor.translate(output.galley_pos.to_vec2()), None);
                    }
                    if self.highlight.as_ref().is_some_and(|h| h.pending()) {
                        ui.ctx().request_repaint();
                    }
                    if output.response.changed() {
                        self.done = false;
                        self.confirm = false;
                    }
                });
        } else {
            ui.allocate_ui_with_layout(
                size,
                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                |ui| {
                    if self.loading.is_some() {
                        ui.spinner();
                    } else {
                        warning(ui, p, &self.error);
                    }
                },
            );
        }
        if truncated {
            caption(
                ui,
                p,
                lang.pick(
                    "Large file. Only the first 512 KB are shown, read-only.",
                    "文件较大，仅显示前 512 KB，不能编辑。",
                ),
            );
        }
        if predict && self.rewrite.is_none() && self.saving.is_none() && !self.composing {
            self.completion
                .request(ui.ctx(), app, &self.path, &self.content);
        }
        if self.saved.is_some() {
            warning(ui, p, &self.error);
        }
        let action = self
            .rewrite
            .as_mut()
            .and_then(|r| r.bar(ui, p, lang, &self.content))
            .or(std::mem::take(&mut self.submit).then_some(Action::Submit));
        if let Some(action) = action {
            self.act(ui.ctx(), app, action);
        }
        let dirty = self.dirty();
        let ready = dirty && self.saving.is_none() && asking;
        let mut save = ready && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::S));
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if edit && self.saved.is_some() {
                    let label = lang.pick("Save", "保存");
                    save |= ui
                        .add_enabled_ui(ready, |ui| primary(ui, p, label, vec2(92., 24.)))
                        .inner
                        .clicked();
                }
                if self.confirm {
                    if ui.button(lang.pick("Discard", "放弃更改")).clicked() {
                        self.discard = true;
                        ui.close();
                    }
                } else if ui.button(lang.pick("Close", "关闭")).clicked() {
                    ui.close();
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if self.confirm {
                        let text = lang.pick("Changes are not saved.", "更改尚未保存。");
                        warning(ui, p, text);
                    } else if self.saving.is_some() {
                        caption(ui, p, lang.pick("Saving...", "正在保存…"));
                    } else if self.done && !dirty {
                        caption(ui, p, lang.pick("Saved", "已保存"));
                    } else if assist && self.rewrite.is_none() {
                        self.assistance(ui, p, app);
                    }
                });
            });
        });
        if save {
            self.save(ui.ctx());
        }
        // The space bar that opened a preview also closes it.
        if !self.edit
            && ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::Space,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
            })
        {
            ui.close();
        }
    }
}

/// A tint over the lines that the model is asked to change.
fn mark_lines(
    ui: &Ui,
    p: Palette,
    output: &egui::text_edit::TextEditOutput,
    content: &str,
    range: std::ops::Range<usize>,
) {
    if range.is_empty() {
        return;
    }
    let cursor = |at: usize| {
        let at = egui::text::CCursor::new(content[..at].chars().count());
        output.galley.pos_from_cursor(at)
    };
    let origin = output.galley_pos;
    let area = Rect::from_x_y_ranges(
        origin.x - 4.0..=output.response.rect.right() - 1.,
        origin.y + cursor(range.start).top()..=origin.y + cursor(range.end).bottom(),
    );
    ui.painter()
        .rect_filled(area, 0., p.accent.gamma_multiply(0.2));
}

/// Numbers in the left margin, and a band across the line with the cursor.
/// A wrapped line has one number, on its first row.
fn line_numbers(ui: &Ui, p: Palette, output: &egui::text_edit::TextEditOutput, font: egui::FontId) {
    let clip = ui.clip_rect();
    let right = output.galley_pos.x - 10.;
    let painter = ui.painter();
    painter.vline(
        output.galley_pos.x - 5.,
        output.response.rect.y_range().shrink(1.),
        egui::Stroke::new(1_f32, p.line),
    );
    let current = output.cursor_range.map(|range| {
        let before = output.galley.text().chars().take(range.primary.index);
        before.filter(|c| *c == '\n').count() + 1
    });
    // Drawn over the text, so it has to be almost transparent.
    let band = if p.dark {
        egui::Color32::from_white_alpha(14)
    } else {
        egui::Color32::from_black_alpha(14)
    };
    let columns = output.galley_pos.x - 4.0..=output.response.rect.right() - 1.;
    let mut line = 1;
    let mut first = true;
    for row in &output.galley.rows {
        let y = output.galley_pos.y + row.rect().top();
        if y > clip.bottom() {
            break;
        }
        let bottom = y + row.rect().height();
        if bottom >= clip.top() {
            let active = current == Some(line);
            if active {
                let area = Rect::from_x_y_ranges(columns.clone(), y..=bottom);
                painter.rect_filled(area, 0., band);
            }
            if first {
                let at = egui::pos2(right, y);
                let ink = if active {
                    p.text
                } else {
                    p.text.gamma_multiply(0.5)
                };
                painter.text(at, Align2::RIGHT_TOP, line, font.clone(), ink);
            }
        }
        first = row.ends_with_newline;
        line += usize::from(first);
    }
}

/// The width of the leading blanks in spaces. egui draws a tab as four spaces.
fn indent(line: &str) -> usize {
    line.chars()
        .map_while(|c| match c {
            ' ' => Some(1),
            '\t' => Some(egui::text::TAB_SIZE),
            _ => None,
        })
        .sum()
}

/// A vertical line under the start of every block that encloses a line.
/// The levels come from the lines above, so any indent width works.
fn indent_guides(
    ui: &Ui,
    p: Palette,
    output: &egui::text_edit::TextEditOutput,
    font: &egui::FontId,
) {
    let clip = ui.clip_rect();
    let space = ui.fonts_mut(|f| f.glyph_width(font, ' '));
    let mut lines = output.galley.text().split('\n');
    let mut levels: Vec<usize> = Vec::new();
    // The indent of the text after a run of blank lines.
    let mut next = None;
    let mut first = true;
    for row in &output.galley.rows {
        let y = output.galley_pos.y + row.rect().top();
        if y > clip.bottom() {
            break;
        }
        // The other rows of a wrapped line have text at the left edge.
        if first && let Some(line) = lines.next() {
            let mut width = indent(line);
            let blank = line.trim().is_empty();
            if blank {
                // Guides continue through blank lines inside a block.
                width = width.max(*next.get_or_insert_with(|| {
                    let text = lines.clone().find(|l| !l.trim().is_empty());
                    text.map_or(0, indent)
                }));
            } else {
                next = None;
                while levels.last().is_some_and(|level| *level >= width) {
                    levels.pop();
                }
            }
            let bottom = y + row.rect().height();
            if bottom >= clip.top() {
                for level in levels.iter().take_while(|level| **level < width) {
                    let x = output.galley_pos.x + *level as f32 * space;
                    let stroke = egui::Stroke::new(1_f32, p.line);
                    ui.painter().vline(x, y..=bottom, stroke);
                }
            }
            if !blank {
                levels.push(width);
            }
        }
        first = row.ends_with_newline;
    }
}

fn failure(lang: Language, e: io::Error) -> String {
    if e.kind() == io::ErrorKind::InvalidInput {
        return lang
            .pick("Only regular files can be opened.", "只能打开普通文件。")
            .into();
    }
    form::failure(lang, e)
}

#[test]
fn text_round_trips_and_binary_content_is_refused() {
    for source in [
        "",
        "a\nb",
        "a\r\nb\r\n",
        "mixed\r\nends\n",
        "\u{feff}中文\n",
    ] {
        let text = Text::decode(source.into()).unwrap();
        assert_eq!(text.encode(&text.content), source.as_bytes());
    }
    let text = Text::decode("a\r\n".into()).unwrap();
    assert_eq!(text.encode("a\nb\n"), b"a\r\nb\r\n");
    assert!(Text::decode(b"a\0b".to_vec()).is_none());
    assert!(Text::decode(b"\xff\xfe".to_vec()).is_none());
    assert!(!Text::decode(vec![b'a'; LIMIT]).unwrap().truncated);
    // A character that crosses the limit is dropped, not refused.
    let text = Text::decode(["a", &"中".repeat(LIMIT / 3 + 1)].concat().into()).unwrap();
    assert!(text.truncated);
    assert!(text.content.ends_with('中'));
}

#[test]
fn wrapped_lines_are_numbered_once_and_a_trailing_newline_starts_a_line() {
    let ctx = Context::default();
    let p = Palette::new(true);
    let mut text = format!("{}\nb\n", "word ".repeat(60));
    let end = text.chars().count();
    let mut rows = 0;
    let mut show = |cursor| {
        ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let edit = TextEdit::multiline(&mut text).desired_width(300.);
                let mut output = edit.show(ui);
                rows = output.galley.rows.len();
                let at = egui::text::CCursor::new(cursor);
                output.cursor_range = Some(egui::text::CCursorRange::one(at));
                let font = egui::FontId::monospace(12.);
                line_numbers(ui, p, &output, font);
            });
        })
        .shapes
    };
    let check = |shapes: Vec<egui::epaint::ClippedShape>| {
        let mut numbers = Vec::new();
        let mut bands = 0;
        for s in shapes {
            match s.shape {
                egui::Shape::Text(t) => numbers.extend(t.galley.text().parse::<u32>()),
                egui::Shape::Rect(r) if r.fill == egui::Color32::from_white_alpha(14) => bands += 1,
                _ => {}
            }
        }
        assert_eq!(numbers, [1, 2, 3]);
        bands
    };
    let first = check(show(3));
    let last = check(show(end));
    assert!(rows > 4);
    // The band covers every row of the wrapped line.
    assert_eq!((first, last), (rows - 2, 1));
}

#[test]
fn indent_guides_follow_the_enclosing_blocks() {
    let guides = |text: &str| {
        let ctx = Context::default();
        let font = egui::FontId::monospace(12.);
        let mut text = text.to_owned();
        let mut at = egui::Pos2::ZERO;
        let mut tops = Vec::new();
        let mut space = 0.;
        let shapes = ctx
            .run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let edit = TextEdit::multiline(&mut text).font(font.clone());
                    let output = edit.desired_width(300.).show(ui);
                    at = output.galley_pos;
                    tops = output.galley.rows.iter().map(|r| r.rect().top()).collect();
                    space = ui.fonts_mut(|f| f.glyph_width(&font, ' '));
                    indent_guides(ui, Palette::new(true), &output, &font);
                });
            })
            .shapes;
        let mut rows = vec![Vec::new(); tops.len()];
        for s in shapes {
            if let egui::Shape::LineSegment { points, .. } = s.shape {
                let row = tops
                    .iter()
                    .position(|y| (at.y + y - points[0].y).abs() < 0.1);
                rows[row.unwrap()].push(((points[0].x - at.x) / space).round() as usize);
            }
        }
        rows
    };
    let none = Vec::<usize>::new;
    // Two and four spaces, and a tab.
    assert_eq!(
        guides("a\n  b\n    c\nd"),
        [none(), vec![0], vec![0, 2], none()]
    );
    assert_eq!(guides("a\n    b\n        c"), [none(), vec![0], vec![0, 4]]);
    assert_eq!(guides("a\n\tb\n\t\tc"), [none(), vec![0], vec![0, 4]]);
    // Blank lines belong to the block around them, or to their own blanks.
    assert_eq!(
        guides("a\n  b\n\n  c\n\nd"),
        [none(), vec![0], vec![0], vec![0], none(), none()]
    );
    assert_eq!(guides("a\n  b\n  \nd"), [none(), vec![0], vec![0], none()]);
    // Only the first row of a wrapped line.
    let wrapped = guides(&format!("a\n  {}", "word ".repeat(30)));
    assert!(wrapped.len() > 3);
    assert_eq!(wrapped[1], [0]);
    assert!(wrapped[2..].iter().all(Vec::is_empty));
}
