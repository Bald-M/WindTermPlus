use super::*;
use crate::{
    Language,
    ui::shortcuts::{ALL, Binding, Chord},
};
use egui::{Rect, Sense};
use std::path::Path;

#[derive(Default)]
pub(in crate::ui) struct Keyboard {
    query: String,
    list_initialized: bool,
    recording: Option<Binding>,
    message: Option<Result<&'static str, String>>,
}

impl Keyboard {
    pub fn filter(&mut self, query: &str) {
        self.query = query.into();
        self.list_initialized = false;
        self.cancel();
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn cancel(&mut self) {
        self.recording = None;
        self.message = None;
    }

    fn assign(
        &mut self,
        cfg: &mut Settings,
        binding: Binding,
        chord: Option<Chord>,
        lang: Language,
    ) {
        if let Some(c) = chord
            && let Err(reason) = binding.check(cfg, c, lang)
        {
            self.message = Some(Err(reason));
            return;
        }
        binding.set(cfg, chord);
        self.cancel();
    }

    /// Take the entire gesture before the modal (including Escape), text fields
    /// or the PTY can act on it. Never inspect or save clipboard contents.
    pub fn capture(
        &mut self,
        cfg: &mut Settings,
        raw: &mut egui::RawInput,
        lang: Language,
        previous: egui::Modifiers,
    ) {
        let Some(binding) = self.recording else {
            return;
        };
        // The window close handler will cancel recording and retain the draft.
        let closing = raw.viewport().close_requested();
        let mut chord = None;
        let mut clipboard = shortcuts::clipboard_chords(raw, previous);
        raw.events.retain(|event| {
            match event {
                Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    repeat: false,
                    ..
                } => {
                    chord.get_or_insert_with(|| Chord::event(*key, *modifiers));
                }
                Event::Copy | Event::Paste(_) | Event::Cut => {
                    chord = chord.or(clipboard.next().map(|input| input.chord));
                }
                Event::Key { .. } | Event::Text(_) | Event::Ime(_) => (),
                _ => return true,
            }
            false
        });
        if closing {
            return;
        }
        if !raw.focused
            || raw
                .events
                .iter()
                .any(|e| matches!(e, Event::PointerButton { pressed: true, .. }))
        {
            self.cancel();
        } else if let Some(c) = chord {
            if c.key == Key::Escape {
                self.cancel();
            } else if matches!(c.key, Key::Delete | Key::Backspace) && c.mods.is_none() {
                self.assign(cfg, binding, None, lang);
            } else {
                self.assign(cfg, binding, Some(c), lang);
            }
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        cfg: &mut Settings,
        p: Palette,
        settings: Option<&Path>,
    ) {
        let l = Language::current(ui.ctx());
        let bounds = ui.available_rect_before_wrap();
        let mut search = controls::Sheet::new(ui, p, 26.);
        let field = search.row(0., 1., search.width() - 26.);
        let response = search.edit_hinted(
            field,
            &mut self.query,
            l.pick("Search actions or keys", "搜索操作或按键"),
            p.muted,
            false,
            None,
        );
        let clear = tool(
            search.ui,
            p,
            field.right_center() + vec2(14., 0.),
            ico::X,
            l.pick("Clear search", "清空搜索"),
            14.,
        );
        if clear.clicked() {
            self.query.clear();
            response.request_focus();
        }
        let changed = clear.clicked() || response.changed() || !self.list_initialized;
        self.list_initialized = true;
        if changed {
            self.cancel();
        }

        let list = Rect::from_min_max(bounds.min + vec2(0., 32.), bounds.max - vec2(0., 72.));
        self.list(ui, cfg, p, list, changed, response);
        self.footer(ui, cfg, p, bounds, settings);
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        cfg: &mut Settings,
        p: Palette,
        list: Rect,
        changed: bool,
        search: egui::Response,
    ) {
        let l = Language::current(ui.ctx());
        let query = self.query.trim().to_lowercase();
        let by_key = Chord::parse(&query);
        ui.painter().rect_filled(list, 0., p.canvas);
        controls::outline(ui, list, p.line);
        let body = &mut sub_ui(ui, list.shrink(1.), "shortcut-list");
        body.spacing_mut().item_spacing.y = 0.;
        let mut scroll = ScrollArea::vertical()
            .scroll_source(NO_DRAG)
            .auto_shrink([false, false]);
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(body, |ui| {
            let mut group = None;
            for &b in ALL {
                let current = b.current(cfg);
                let label = current
                    .map(Chord::label)
                    .unwrap_or_else(|| l.pick("Unbound", "未绑定").to_owned());
                let category = l.pick(b.group.0, b.group.1);
                if !query.is_empty()
                    && !(by_key.is_some() && by_key == current)
                    && ![
                        b.en,
                        b.zh,
                        b.group.0,
                        b.group.1,
                        &label,
                        &current.map(Chord::name).unwrap_or_default(),
                    ]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
                {
                    continue;
                }
                if group != Some(category) {
                    group = Some(category);
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
                    ui.painter().rect_filled(r, 0., p.caret_line);
                    text(
                        ui,
                        r.left_center() + vec2(8., 0.),
                        Align2::LEFT_CENTER,
                        category,
                        12.,
                        p.text,
                    );
                }
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                if self.row(ui, p, r, b, current, &label) {
                    search.surrender_focus();
                    self.recording = Some(b);
                    self.message = None;
                }
                if current.is_some()
                    && tool(
                        ui,
                        p,
                        r.right_center() - vec2(40., 0.),
                        ico::BACKSPACE,
                        l.pick("Unbind", "取消绑定"),
                        15.,
                    )
                    .clicked()
                {
                    self.assign(cfg, b, None, l);
                }
                if b.modified(cfg) {
                    let default = b
                        .default
                        .map(Chord::label)
                        .unwrap_or_else(|| l.pick("Unbound", "未绑定").into());
                    let hint =
                        crate::language::local_format!(l, "Reset to {default}", "恢复为 {default}");
                    if tool(
                        ui,
                        p,
                        r.right_center() - vec2(14., 0.),
                        ico::ARROW_COUNTER_CLOCKWISE,
                        &hint,
                        15.,
                    )
                    .clicked()
                    {
                        self.assign(cfg, b, b.default, l);
                    }
                }
            }
            if group.is_none() {
                ui.add_space(16.);
                ui.vertical_centered(|ui| {
                    ui.label(l.pick("No matching shortcuts", "没有匹配的快捷键"))
                });
            }
        });
    }

    fn row(
        &self,
        ui: &mut Ui,
        p: Palette,
        r: Rect,
        b: Binding,
        current: Option<Chord>,
        label: &str,
    ) -> bool {
        let l = Language::current(ui.ctx());
        let active = self.recording.is_some_and(|target| target.id == b.id);
        let right = r.right() - 55.;
        let width = (r.width() * 0.34).clamp(94., 166.);
        let keys = Rect::from_min_max(
            egui::pos2(right - width, r.top() + 3.),
            egui::pos2(right, r.bottom() - 3.),
        );
        let title = r.with_max_x(keys.left() - 5.).with_min_x(r.left() + 8.);
        let row = ui
            .interact(r.with_max_x(right), ui.id().with(b.id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{}    {}", b.title(l), label));
        row.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("{}    {}", b.title(l), label),
            )
        });
        if active || row.hovered() || row.has_focus() {
            ui.painter()
                .rect_filled(r, 0., if active { p.selected } else { p.hover });
        }
        clipped(ui, title, b.title(l), 12., p.text);
        ui.painter().rect_filled(
            keys,
            4.,
            if active {
                p.accent
            } else if p.dark {
                p.field
            } else {
                p.raised
            },
        );
        let ink = if active {
            p.on_accent
        } else if current.is_none() {
            p.muted
        } else if current != b.default {
            theme::hex(if p.dark { 0x79c4ff } else { 0x005b9f })
        } else {
            p.text
        };
        let value = if active {
            l.pick("Press keys…", "请按下组合键…")
        } else {
            label
        };
        if label_width(ui, value) < keys.width() - 4. {
            text(ui, keys.center(), Align2::CENTER_CENTER, value, 12., ink);
        } else {
            clipped(ui, keys.shrink(3.), value, 12., ink);
        }
        row.clicked() || row.double_clicked()
    }

    fn footer(
        &mut self,
        ui: &mut Ui,
        cfg: &mut Settings,
        p: Palette,
        bounds: Rect,
        settings: Option<&Path>,
    ) {
        let l = Language::current(ui.ctx());
        let (note, color) = match &self.message {
            Some(Err(e)) => (e.as_str(), p.danger),
            Some(Ok(s)) => (*s, p.text),
            None if self.recording() => (
                l.pick(
                    "Esc cancels · Backspace unbinds",
                    "Esc 取消录入 · 退格键取消绑定",
                ),
                p.text,
            ),
            None => (
                l.pick(
                    "Click a shortcut to change it. Apply to save.",
                    "点击快捷键进行录入，应用设置后生效。",
                ),
                p.muted,
            ),
        };
        let note_rect = Rect::from_min_size(
            bounds.left_bottom() - vec2(0., 69.),
            vec2(bounds.width(), 34.),
        );
        ui.put(
            note_rect,
            egui::Label::new(RichText::new(note).color(color).size(12.))
                .wrap()
                .selectable(false),
        );
        let left = bounds.left_bottom() - vec2(0., 29.);
        let button = |ui: &mut Ui, x, width, label| {
            controls::button(
                ui,
                p,
                Rect::from_min_size(left + vec2(x, 0.), vec2(width, 24.)),
                label,
                false,
                true,
            )
        };
        let file = || rfd::FileDialog::new().add_filter("JSON", &["json"]);
        if button(ui, 0., 74., l.pick("Import", "导入")).clicked()
            && let Some(path) = file().pick_file()
        {
            self.message = Some(
                cfg.import_shortcuts(&path)
                    .map(|()| l.pick("Imported. Apply to save.", "已导入，应用设置后生效。")),
            );
        }
        if button(ui, 80., 74., l.pick("Export", "导出")).clicked()
            && let Some(path) = file().set_file_name("windterm-shortcuts.json").save_file()
        {
            self.message = Some(
                cfg.export_shortcuts(&path, settings)
                    .map(|()| l.pick("Shortcuts exported.", "快捷键已导出。")),
            );
        }
        if button(
            ui,
            bounds.width() - 104.,
            104.,
            l.pick("Reset All", "全部恢复默认"),
        )
        .clicked()
        {
            cfg.reset_shortcuts();
            self.message = Some(Ok(l.pick(
                "Defaults restored. Apply to save.",
                "已恢复默认快捷键，应用设置后生效。",
            )));
        }
    }
}
