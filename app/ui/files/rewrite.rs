//! Writing and changing code in the file editor from a request in words.
use super::*;
use crate::{
    Language,
    ai::{Job, blocking, code, provider::connect},
};
use dialogs::{caption, field, warning};
use std::ops::Range;

/// Unchanged lines shown around a change.
const CONTEXT: usize = 3;
/// Larger changes are shown as one removed and one added block.
const MAX_CELLS: usize = 1_000_000;
/// Long replies take longer than the commands that the setting is meant for.
const PATIENCE: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Both,
    Old,
    New,
}

struct Change {
    text: String,
    lines: Vec<(Side, String)>,
}

enum Stage {
    Ask(String),
    Loading(Job<String>),
    Ready(Change),
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Action {
    Submit,
    Apply,
    Close,
    Edit,
}

pub(super) struct Rewrite {
    /// The lines to replace, in bytes. An empty range that does not start a
    /// line adds new lines below it.
    pub range: Range<usize>,
    request: String,
    stage: Stage,
}

pub(super) fn request_id() -> egui::Id {
    egui::Id::new("remote-file-request")
}

/// The whole lines around a selection.
pub(super) fn lines(content: &str, selection: Range<usize>) -> Range<usize> {
    let start = content[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    let mut end = selection.end;
    // A selection of whole lines ends at the start of the next one.
    if end > selection.start && content[..end].ends_with('\n') {
        end -= 1;
    }
    end += content[end..].find('\n').unwrap_or(content.len() - end);
    if selection.is_empty() && !content[start..end].trim().is_empty() {
        return end..end;
    }
    start..end
}

fn diff(old: &[&str], new: &[&str]) -> Vec<(Side, String)> {
    let same = |(a, b): &(&&str, &&str)| a == b;
    let head = old.iter().zip(new).take_while(same).count();
    let (a, b) = (&old[head..], &new[head..]);
    let tail = a.iter().rev().zip(b.iter().rev()).take_while(same).count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    let mut out = Vec::new();
    let mut push = |side, text: &str| out.push((side, text.to_owned()));
    old[..head].iter().for_each(|s| push(Side::Both, s));
    let (mut i, mut j) = (0, 0);
    if a.len() * b.len() <= MAX_CELLS {
        // The longest common subsequence of a[i..] and b[j..].
        let width = b.len() + 1;
        let mut table = vec![0_u32; (a.len() + 1) * width];
        for i in (0..a.len()).rev() {
            for j in (0..b.len()).rev() {
                table[i * width + j] = if a[i] == b[j] {
                    table[(i + 1) * width + j + 1] + 1
                } else {
                    table[(i + 1) * width + j].max(table[i * width + j + 1])
                };
            }
        }
        while i < a.len() && j < b.len() {
            if a[i] == b[j] {
                push(Side::Both, a[i]);
                (i, j) = (i + 1, j + 1);
            } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
                push(Side::Old, a[i]);
                i += 1;
            } else {
                push(Side::New, b[j]);
                j += 1;
            }
        }
    }
    a[i..].iter().for_each(|s| push(Side::Old, s));
    b[j..].iter().for_each(|s| push(Side::New, s));
    old[old.len() - tail..]
        .iter()
        .for_each(|s| push(Side::Both, s));
    out
}

impl Rewrite {
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            request: String::new(),
            stage: Stage::Ask(String::new()),
        }
    }

    pub fn asking(&self) -> bool {
        matches!(self.stage, Stage::Ask(_))
    }

    pub fn ready(&self) -> bool {
        matches!(self.stage, Stage::Ready(_))
    }

    /// The new content of the range, once the user accepts it.
    pub fn result(self, content: &str) -> Option<(Range<usize>, String)> {
        let Stage::Ready(Change { mut text, .. }) = self.stage else {
            return None;
        };
        let before = &content[..self.range.start];
        if self.range.is_empty() && !before.is_empty() && !before.ends_with('\n') {
            text.insert(0, '\n');
        }
        let mut range = self.range;
        if text.is_empty() {
            // Remove the lines and not only their text.
            if content[range.end..].starts_with('\n') {
                range.end += 1;
            } else if before.ends_with('\n') {
                range.start -= 1;
            }
        }
        Some((range, text))
    }

    pub fn edit_request(&mut self, ctx: &Context) {
        self.stage = Stage::Ask(String::new());
        ctx.memory_mut(|m| m.request_focus(request_id()));
    }

    pub fn submit(&mut self, ctx: &Context, app: &TerminalApp, path: &Path, content: &str) {
        let lang = app.cfg.language;
        let request = self.request.trim().to_owned();
        if request.is_empty() || !self.asking() {
            return;
        }
        ctx.memory_mut(|m| m.request_focus(request_id()));
        let cfg = &app.cfg.ai;
        let endpoint = if cfg.configured() {
            cfg.endpoint()
        } else {
            Err(UiError::new(
                "Choose a service and a model in Preferences first",
                "请先在偏好设置中选择服务和模型",
            ))
        };
        let mut endpoint = match endpoint {
            Ok(endpoint) => endpoint,
            Err(e) => {
                self.stage = Stage::Ask(e.text(lang));
                return;
            }
        };
        endpoint.timeout = endpoint.timeout.max(PATIENCE);
        let vault = app.assistant.vault.clone();
        let (path, content, range) = (path.to_owned(), content.to_owned(), self.range.clone());
        self.stage = Stage::Loading(Job::start(ctx, async move {
            let excerpt = blocking(move || code::Excerpt::new(&path, &content, range)).await?;
            let base = endpoint.base.clone();
            let key = blocking(move || vault.get(&base)).await?;
            code::rewrite(connect(endpoint, key)?, excerpt, request).await
        }));
    }

    pub fn poll(&mut self, ctx: &Context, lang: Language, content: &str) {
        let Stage::Loading(job) = &self.stage else {
            return;
        };
        let Some(result) = job.poll() else { return };
        self.stage = match result {
            Ok(text) => {
                // Nothing in the window may take the Enter that applies the change.
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                let before: Vec<_> = content[..self.range.start].lines().collect();
                let old = &content[self.range.clone()];
                let old: Vec<_> = if old.trim().is_empty() {
                    Vec::new()
                } else {
                    old.split('\n').collect()
                };
                let after = &content[self.range.end..];
                let after = after.strip_prefix('\n').unwrap_or(after);
                let context = |s: &&str| (Side::Both, (*s).to_owned());
                let first = before.len().saturating_sub(CONTEXT);
                let mut lines: Vec<_> = before[first..].iter().map(context).collect();
                let new = text.split('\n').filter(|_| !text.is_empty());
                lines.extend(diff(&old, &new.collect::<Vec<_>>()));
                lines.extend(after.lines().take(CONTEXT).map(|s| context(&s)));
                Stage::Ready(Change { text, lines })
            }
            Err(e) => {
                ctx.memory_mut(|m| m.request_focus(request_id()));
                Stage::Ask(e.text(lang))
            }
        };
    }

    /// The suggested change in place of the editor.
    pub fn preview(&self, ui: &mut Ui, p: Palette, size: egui::Vec2, font: &egui::FontId) -> bool {
        let Stage::Ready(change) = &self.stage else {
            return false;
        };
        let frame = egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .stroke(egui::Stroke::new(1_f32, p.line));
        frame.show(ui, |ui| {
            ScrollArea::both()
                .id_salt("remote-file-change")
                .max_height(size.y - 2.)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    let least = ui.available_width();
                    for (side, line) in &change.lines {
                        let (mark, fill) = match side {
                            Side::Both => (' ', egui::Color32::TRANSPARENT),
                            Side::Old => ('-', egui::Color32::from_rgb(220, 60, 60)),
                            Side::New => ('+', egui::Color32::from_rgb(40, 160, 80)),
                        };
                        let ink = if *side == Side::Both { p.muted } else { p.text };
                        let text = format!("{mark} {line}");
                        let galley = ui.painter().layout_no_wrap(text, font.clone(), ink);
                        let extent = vec2(least.max(galley.size().x + 12.), galley.size().y);
                        let (rect, _) = ui.allocate_exact_size(extent, egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, 0., fill.gamma_multiply(0.25));
                        ui.painter().galley(rect.min + vec2(6., 0.), galley, ink);
                    }
                });
        });
        true
    }

    /// The bar under the editor.
    pub fn bar(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        lang: Language,
        content: &str,
    ) -> Option<Action> {
        let mut action = None;
        let selected = &content[self.range.clone()];
        let selected = if selected.trim().is_empty() {
            0
        } else {
            selected.matches('\n').count() + 1
        };
        ui.horizontal(|ui| {
            let layout = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(layout, |ui| match &self.stage {
                Stage::Ask(_) => {
                    let label = lang.pick("Generate", "生成");
                    let ready = !self.request.trim().is_empty();
                    if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                        action = Some(Action::Submit);
                    }
                    for (label, request) in [
                        (
                            lang.pick("Fix", "修复问题"),
                            lang.pick(
                                "Find and fix the bugs in this code. Keep its behavior and style otherwise.",
                                "找出并修复这段代码中的错误，其余行为和风格保持不变。",
                            ),
                        ),
                        (
                            lang.pick("Comment", "加注释"),
                            lang.pick(
                                "Add short, useful comments in English. Do not change the code.",
                                "添加简洁有用的中文注释，不要修改代码。",
                            ),
                        ),
                    ] {
                        let button = ui.add_enabled(selected > 0, egui::Button::new(label));
                        if button
                            .on_disabled_hover_text(lang.pick("Select code first", "请先选中代码"))
                            .clicked()
                        {
                            self.request = request.into();
                            action = Some(Action::Submit);
                        }
                    }
                    let hint = match selected {
                        0 => lang
                            .pick("What to write at the cursor", "要在光标处写什么")
                            .to_owned(),
                        n => crate::language::local_format!(
                            lang,
                            "How to change the {} selected lines",
                            "如何修改选中的 {} 行",
                            n
                        ),
                    };
                    ui.add(field(&mut self.request, &hint).id(request_id()));
                }
                Stage::Loading(_) => {
                    if ui.button(lang.pick("Stop", "停止")).clicked() {
                        action = Some(Action::Edit);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Spinner::new().size(12.));
                        caption(ui, p, lang.pick("Generating...", "正在生成…"));
                    });
                }
                Stage::Ready(change) => {
                    let label = lang.pick("Apply ↵", "应用 ↵");
                    if primary(ui, p, label, vec2(92., 24.)).clicked() {
                        action = Some(Action::Apply);
                    }
                    if ui.button(lang.pick("Discard", "放弃")).clicked() {
                        action = Some(Action::Close);
                    }
                    if ui.button(lang.pick("Edit Request", "修改要求")).clicked() {
                        action = Some(Action::Edit);
                    }
                    let count = |side| change.lines.iter().filter(|l| l.0 == side).count();
                    let text = format!("+{}  −{}", count(Side::New), count(Side::Old));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        caption(ui, p, &text);
                    });
                }
            });
        });
        if let Stage::Ask(error) = &self.stage {
            warning(ui, p, error);
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selections_grow_to_whole_lines() {
        let text = "ab\n  cd\n\nef";
        assert_eq!(lines(text, 1..1), 2..2);
        assert_eq!(lines(text, 1..2), 0..2);
        assert_eq!(lines(text, 0..3), 0..2);
        assert_eq!(lines(text, 1..4), 0..7);
        assert_eq!(lines(text, 8..8), 8..8);
        assert_eq!(lines(text, 11..11), 11..11);
        assert_eq!(lines("a\n   \nb", 4..4), 2..5);
        assert_eq!(lines("", 0..0), 0..0);
    }

    #[test]
    fn differences_keep_the_common_lines() {
        let show = |old: &str, new: &str| {
            let split = |s: &'static str| s.split_terminator(',').collect::<Vec<_>>();
            let (old, new) = (old.to_owned().leak(), new.to_owned().leak());
            let lines = diff(&split(old), &split(new));
            let mark = |side| match side {
                Side::Both => ' ',
                Side::Old => '-',
                Side::New => '+',
            };
            let lines = lines.iter().map(|(s, t)| format!("{}{t}", mark(*s)));
            lines.collect::<Vec<_>>().join("|")
        };
        assert_eq!(show("a,b,c", "a,x,b,c"), " a|+x| b| c");
        assert_eq!(show("a,b,c,d", "a,c,e,d"), " a|-b| c|+e| d");
        assert_eq!(show("a,a", "a"), " a|-a");
        assert_eq!(show("", "a"), "+a");
        assert_eq!(show("a", "b"), "-a|+b");
    }
}
