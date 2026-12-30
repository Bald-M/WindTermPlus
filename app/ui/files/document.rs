//! A remote text file in a window. The space bar opens it read-only.
use super::*;
use crate::Language;
use dialogs::{caption, warning};
use egui::TextEdit;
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
        }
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

    pub(in crate::ui) fn show(&mut self, ui: &mut Ui, p: Palette, app: &mut TerminalApp) {
        let lang = app.cfg.language;
        self.poll(ui.ctx(), app);
        let path = self.path.to_string_lossy();
        ui.add(egui::Label::new(path.as_ref()).truncate())
            .on_hover_text(path.as_ref());
        let size = vec2(
            ui.available_width(),
            (ui.ctx().content_rect().height() - 190.).clamp(80., 480.),
        );
        let truncated = self.saved.as_ref().is_some_and(|text| text.truncated);
        let edit = self.edit && !truncated;
        if self.saved.is_some() {
            ScrollArea::vertical()
                .max_height(size.y)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let font = egui::FontId::monospace(12.);
                    let digits = (self.content.matches('\n').count() + 1).to_string().len();
                    let digit = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
                    // At least two digits, so short files keep a steady margin.
                    let gutter = (digits.max(2) as f32 * digit).ceil() + 16.;
                    let mut view = self.content.as_str();
                    let text = if edit {
                        TextEdit::multiline(&mut self.content)
                    } else {
                        TextEdit::multiline(&mut view)
                    };
                    let mut highlight = self.highlight.as_mut();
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
                        ui.fonts_mut(|f| f.layout_job(job))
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
                    line_numbers(ui, p, &output, font);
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
        if self.saved.is_some() {
            warning(ui, p, &self.error);
        }
        let dirty = self.dirty();
        let ready = dirty && self.saving.is_none();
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
