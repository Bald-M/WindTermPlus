//! Compact controls shared by the session editor and preferences. All positions
//! are logical points within the scrollable page, never screen coordinates.
use super::*;
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, pos2};

mod table;
pub(super) use table::property_table;

pub(super) use crate::ui::widgets::mnemonic as label;

fn disabled_text(p: Palette) -> Color32 {
    Color32::from_gray(if p.dark { 85 } else { 128 })
}

#[test]
fn default_buttons_keep_native_color_at_every_display_scale() {
    for scale in [1., 1.25, 1.5, 2., 3.] {
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(scale);
        let frame = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(80., 24.));
                button(ui, Palette::new(true), rect, "Save", true, true);
                bevel::draw(ui, rect, bevel::Style::DefaultHover, true);
            });
        });
        let mut count = 0;
        for (_, delta) in frame.textures_delta.set {
            let egui::ImageData::Color(image) = delta.image;
            if matches!(image.size, [12, 24] | [24, 48]) {
                let edge = image[(image.width() / 2, 0)];
                assert_eq!(edge, Color32::from_rgb(90, 158, 230), "{scale}×");
                count += 1;
            }
        }
        assert_eq!(count, 2);
    }
}

#[test]
fn long_folder_hints_are_elided_without_replacing_the_value() {
    let ctx = egui::Context::default();
    let hint = "/tmp/reference/settings/dark/Downloads";
    let mut value = String::new();
    let out = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut sheet = Sheet::new(ui, Palette::new(true), 60.);
            sheet.path_with_hint(sheet.row(0., 10., 140.), &mut value, true, hint, None);
        });
    });
    let expected = shortened(hint, 96.);
    assert_ne!(expected, hint);
    assert!(out.shapes.iter().any(|s| matches!(
        &s.shape, egui::Shape::Text(t) if t.galley.text()==expected.as_ref()
    )));
    assert!(value.is_empty());
}

#[test]
fn the_edit_caret_is_a_single_point_wide_and_contrasts_with_its_paper() {
    for dark in [false, true] {
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.visuals.text_cursor.blink = false);
        let mut value = String::new();
        let mut draw = || {
            ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let mut sheet = Sheet::new(ui, Palette::new(dark), 60.);
                    sheet.edit(sheet.row(0., 10., 140.), &mut value, "", true);
                });
            })
        };
        let _ = draw();
        let frame = draw();
        let ink = Color32::from_gray(if dark { 227 } else { 0 });
        assert!(frame.shapes.iter().any(|s| {
            matches!(&s.shape, egui::Shape::Rect(r) if r.rect.size() == vec2(1., 16.) && r.fill == ink)
        }));
    }
}

pub(super) fn outline(ui: &Ui, rect: Rect, color: Color32) {
    ui.painter()
        .rect_stroke(rect, 0., Stroke::new(1_f32, color), StrokeKind::Inside);
}

pub(super) fn button(
    ui: &mut Ui,
    p: Palette,
    r: Rect,
    name: &str,
    default: bool,
    enabled: bool,
) -> Response {
    let style = if !enabled {
        bevel::Style::Disabled
    } else if default {
        bevel::Style::Default
    } else {
        bevel::Style::Normal
    };
    styled_button(ui, p, r, name, style, enabled)
}

fn styled_button(
    ui: &mut Ui,
    p: Palette,
    r: Rect,
    name: &str,
    style: bevel::Style,
    enabled: bool,
) -> Response {
    let plain = name.replace('&', "");
    let response = if enabled {
        hit(ui, r, &plain)
    } else {
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        ui.interact(r, id, Sense::hover())
    };
    let down = enabled && response.is_pointer_button_down_on();
    if down && !response.has_focus() {
        response.request_focus();
    }
    let style = if down && response.contains_pointer() {
        bevel::Style::Pressed
    } else {
        let style = if enabled && style == bevel::Style::Normal && response.has_focus() {
            bevel::Style::Default
        } else {
            style
        };
        if enabled && response.hovered() {
            style.hovered()
        } else {
            style
        }
    };
    bevel::draw(ui, r, style, p.dark);
    let color = if enabled { p.text } else { disabled_text(p) };
    #[cfg(target_os = "macos")]
    if !p.dark && bevel::label(ui, r, name, color, style) {
        return response;
    }
    if plain.is_ascii() {
        let x = r.center().x - theme::ui_width(&plain) / 2.;
        let start = pos2(x, r.center().y);
        let scale = ui.ctx().pixels_per_point();
        if cfg!(target_os = "macos")
            && matches!(scale, 1. | 2.)
            && name.starts_with('&')
            && name.len() >= 2
            && ui.input(|input| input.viewport().native_pixels_per_point.is_some())
        {
            // Centered push buttons align the leading shortcut separately.
            // Only split the run when Core Text will position its glyphs.
            let aligned = pos2((x * scale).floor() / scale, start.y);
            label(ui, aligned, &name[..2], color);
            let advance = theme::glyph_advance(char::from(name.as_bytes()[1]), 12.);
            label(ui, start + vec2(advance, 0.), &name[2..], color);
        } else {
            label(ui, start, name, color);
        }
    } else {
        text(ui, r.center(), Align2::CENTER_CENTER, &plain, 12., color);
    }
    response
}

pub(super) struct Sheet<'a> {
    pub ui: &'a mut Ui,
    pub p: Palette,
    pub lang: crate::Language,
    /// Give the keyboard to the next drop-down.
    pub focus_combo: bool,
    session_fields: Option<(&'a mut std::collections::HashSet<egui::Id>, bool)>,
    rect: Rect,
}
impl<'a> Sheet<'a> {
    pub fn new(ui: &'a mut Ui, p: Palette, height: f32) -> Self {
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        Self {
            lang: crate::Language::current(ui.ctx()),
            focus_combo: false,
            session_fields: None,
            ui,
            p,
            rect,
        }
    }
    pub fn session_fields(
        &mut self,
        visited: &'a mut std::collections::HashSet<egui::Id>,
        local: bool,
    ) {
        self.session_fields = Some((visited, local));
    }
    pub fn width(&self) -> f32 {
        self.rect.width()
    }
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y)
    }
    pub fn row(&self, x: f32, y: f32, width: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(width.max(1.), 24.))
    }
    pub fn caption(&self, x: f32, y: f32, name: &str) {
        label(self.ui, self.at(x, y), name, self.p.text);
    }
    pub fn frame(&self, y: f32, h: f32) {
        outline(
            self.ui,
            Rect::from_min_size(self.at(0., y), vec2(self.width(), h)),
            if self.p.dark {
                self.p.inactive_tab
            } else {
                self.p.line
            },
        );
    }
    pub fn field_background(&self, r: Rect) {
        if !self.p.dark {
            self.ui.painter().rect_filled(r, 0., self.p.canvas);
        }
    }
    pub fn check(&mut self, y: f32, name: &str, value: &mut bool) {
        self.check_at(self.row(0., y, self.width()), name, value);
    }
    pub fn check_at(&mut self, r: Rect, name: &str, value: &mut bool) -> Response {
        let response = hit(self.ui, r, &name.replace('&', ""));
        if response.clicked() {
            *value = !*value;
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::Checkbox,
                true,
                *value,
                name.replace('&', ""),
            )
        });
        self.paint_check(r, name, *value, response.has_focus());
        response
    }
    pub fn fixed_check(&mut self, y: f32, name: &str, value: bool, hint: &str) {
        let r = self.row(0., y, self.width());
        self.paint_check(r, name, value, false);
        self.explain(r, hint);
    }
    pub fn explain(&mut self, r: Rect, hint: &str) {
        let id = self.ui.next_auto_id();
        self.ui.skip_ahead_auto_ids(1);
        self.ui.interact(r, id, Sense::hover()).on_hover_text(hint);
    }
    pub fn paint_check(&self, r: Rect, name: &str, value: bool, hot: bool) {
        let stroke = if hot {
            self.p.accent
        } else if self.p.dark {
            self.p.muted
        } else {
            Color32::BLACK
        };
        crate::ui::icons::checkbox(self.ui, r.min, value, stroke, !self.p.dark);
        label(self.ui, r.left_center() + vec2(30., 0.), name, self.p.text);
    }
    pub fn radio(&mut self, r: Rect, name: &str, checked: bool, enabled: bool) -> bool {
        let response = hit(self.ui, r, &name.replace('&', ""));
        let ink = if enabled {
            self.p.text
        } else {
            disabled_text(self.p)
        };
        let stroke = if !enabled {
            None
        } else if response.has_focus() {
            Some(self.p.accent)
        } else {
            Some(self.p.tool_ink())
        };
        crate::ui::icons::radio(self.ui, r, checked, stroke, !self.p.dark);
        label(self.ui, r.left_center() + vec2(30., 0.), name, ink);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                enabled,
                checked,
                name.replace('&', ""),
            )
        });
        enabled && response.clicked()
    }
    pub fn edit(&mut self, r: Rect, val: &mut String, hint: &str, focus: bool) -> Response {
        self.edit_with_id(r, val, hint, focus, None)
    }
    /// An empty field stands for `value`, so show it like entered text.
    pub fn edit_or(&mut self, r: Rect, val: &mut String, value: &str) -> Response {
        self.edit_hinted(r, val, value, self.p.text, false, None)
    }
    pub fn edit_with_id(
        &mut self,
        r: Rect,
        val: &mut String,
        hint: &str,
        focus: bool,
        id: Option<egui::Id>,
    ) -> Response {
        self.edit_hinted(r, val, hint, self.p.line, focus, id)
    }
    pub(super) fn edit_hinted(
        &mut self,
        r: Rect,
        val: &mut String,
        hint: &str,
        ink: Color32,
        focus: bool,
        id: Option<egui::Id>,
    ) -> Response {
        self.field_background(r);
        let mut id = id.unwrap_or_else(|| self.ui.next_auto_id());
        // Modal IDs are reused across drafts. Keep undo within a draft and
        // protocol, including when a page is hidden and reopened.
        if let Some((visited, local)) = &mut self.session_fields {
            if *local {
                id = id.with("shell");
            }
            if visited.insert(id) {
                line_edit::reset(self.ui, id);
            }
        }
        self.ui.skip_ahead_auto_ids(1);
        let length = val.chars().count();
        let hint = RichText::new(hint).monospace().size(12.).color(ink);
        let field = field(val, "").hint_text(hint).text_color(self.p.text);
        let area = r.shrink2(vec2(5., 0.));
        let edit = line_edit::show(self.ui, area, self.p.canvas, id, length, field);
        if focus {
            edit.request_focus();
        }
        outline(
            self.ui,
            r,
            if edit.has_focus() || focus {
                self.p.focus()
            } else {
                self.p.line
            },
        );
        edit
    }
    pub fn path_with_hint(
        &mut self,
        r: Rect,
        val: &mut String,
        folder: bool,
        hint: &str,
        id: Option<egui::Id>,
    ) -> Response {
        self.path_picker(r, val, hint, id, |dialog| {
            if folder {
                dialog.pick_folder()
            } else {
                dialog.pick_file()
            }
            .map(|path| path.to_string_lossy().into_owned())
        })
    }

    pub fn output_path(&mut self, r: Rect, val: &mut String) -> Response {
        self.path_picker(r, val, "", None, |dialog| {
            dialog
                .save_file()
                .map(|path| crate::LogOptions::picked_path(&path))
        })
    }

    fn path_picker(
        &mut self,
        r: Rect,
        val: &mut String,
        hint: &str,
        id: Option<egui::Id>,
        pick: impl FnOnce(rfd::FileDialog) -> Option<String>,
    ) -> Response {
        self.field_background(r);
        let divider = r.right() - 32.;
        let field = r.with_max_x(divider - 2.);
        // Reserve the same two five-point margins as the editable text.
        let hint = shortened(hint, field.width() - 10.);
        let edit = self.edit_with_id(field, val, &hint, false, id);
        self.ui.painter().rect_filled(
            r.with_min_x(field.right() - 1.)
                .with_max_x(divider)
                .shrink2(vec2(0., 1.)),
            0.,
            self.p.canvas,
        );
        outline(
            self.ui,
            r,
            if edit.has_focus() {
                self.p.focus()
            } else {
                self.p.line
            },
        );
        self.divider(r, divider);
        let browse = r.with_min_x(divider + 2.);
        let response = hit(self.ui, browse, self.lang.pick("Browse...", "浏览…"));
        if response.hovered() {
            let face =
                Rect::from_min_max(pos2(r.right() - 29., r.top() + 3.), r.max - vec2(1., 3.));
            crate::ui::widgets::raise_side_button(self.ui, self.p, face);
        }
        text(
            self.ui,
            pos2(
                browse.center().x - 3. * theme::UI_ADVANCE / 2.,
                r.center().y,
            ),
            Align2::LEFT_CENTER,
            "...",
            12.,
            self.p.text,
        );
        if response.clicked()
            && let Some(path) = pick(rfd::FileDialog::new())
        {
            *val = path;
        }
        edit
    }
    pub fn divider(&self, r: Rect, divider: f32) {
        let colors = if self.p.dark {
            [0x3e3e3e, 0x4b4b4b]
        } else {
            [0xafafaf, 0xd3d3d3]
        };
        let center = r.center().y
            - if self.ui.ctx().pixels_per_point() == 1. {
                0.
            } else {
                0.5
            };
        for (i, ink) in colors.into_iter().enumerate() {
            self.ui.painter().rect_filled(
                Rect::from_center_size(pos2(divider + i as f32, center), vec2(1., 10.)),
                0.,
                theme::hex(ink),
            );
        }
    }
    pub fn arrow(&self, r: Rect) {
        crate::ui::icons::spin_arrow(self.ui, r.right_center() - vec2(9., 0.5), true);
    }
    pub fn inactive_number(&mut self, r: Rect, contents: &str, tip: &str) {
        let (inset, ink) = if self.p.dark {
            self.disabled_background(r.shrink2(vec2(0., 1.)));
            self.arrows(r.with_max_x(r.right() + 1.));
            (4., self.p.text)
        } else {
            self.disabled_background(r);
            self.arrows(r);
            (5., disabled_text(self.p))
        };
        clipped(self.ui, r.shrink2(vec2(inset, 0.)), contents, 12., ink);
        self.explain(r, tip);
    }
    /// A drop-down that another setting switches off.
    pub fn disabled_combo(&mut self, r: Rect, contents: &str, tip: &str) {
        let r = r.with_max_y(r.top() + 23.);
        self.disabled_background(r);
        self.arrow(r);
        let (inset, ink) = if self.p.dark {
            (5., self.p.text)
        } else {
            (3., disabled_text(self.p))
        };
        clipped(self.ui, r.shrink2(vec2(inset, 0.)), contents, 12., ink);
        self.explain(r, tip);
    }
    fn disabled_background(&self, r: Rect) {
        if self.p.dark {
            self.ui.painter().rect_filled(r, 0., self.p.inactive_tab);
        } else {
            self.ui.painter().rect_filled(r, 0., self.p.tab());
            outline(self.ui, r, self.p.line);
        }
    }
    pub fn disabled_hint(&mut self, r: Rect, hint: &str, tip: &str) {
        self.disabled_background(r);
        field_text(self.ui, r.shrink2(vec2(5., 0.)), hint, self.p.line);
        self.explain(r, tip);
    }
    pub fn display_path(&mut self, r: Rect, value: &str, inactive: bool, tip: &str) {
        let divider = r.right() - 32.;
        let field = r.with_min_x(r.left() + 5.).with_max_x(divider - 7.);
        let ink = if inactive {
            self.disabled_background(r);
            if self.p.dark {
                self.p.text
            } else {
                disabled_text(self.p)
            }
        } else {
            self.field_background(r);
            outline(self.ui, r, self.p.line);
            self.p.line
        };
        field_text(self.ui, field, value, ink);
        self.divider(r, divider);
        let color = if inactive {
            disabled_text(self.p)
        } else {
            self.p.text
        };
        text(
            self.ui,
            pos2(divider + 17., r.center().y),
            Align2::CENTER_CENTER,
            "...",
            12.,
            color,
        );
        self.explain(r, tip);
    }
    pub fn readout(&self, r: Rect, contents: &str, arrow: bool) {
        let r = if arrow {
            r.with_max_y(r.top() + 23.)
        } else {
            r
        };
        self.field_background(r);
        outline(self.ui, r, self.p.line);
        if arrow {
            self.arrow(r);
        }
        let inset = if arrow && !self.p.dark { 3. } else { 5. };
        let field = r.shrink2(vec2(inset, 0.));
        if arrow {
            let label = field.with_max_x(field.right() - 14.);
            clipped(self.ui, label, contents, 12., self.p.text);
        } else {
            field_text(self.ui, field, contents, self.p.text);
        }
    }
    pub fn arrows(&self, r: Rect) {
        for sign in [-1., 1.] {
            let at = r.right_center() + vec2(-9., sign * 4.5 - 1.5);
            crate::ui::icons::spin_arrow(self.ui, at, sign > 0.);
        }
    }
    pub fn number(
        &mut self,
        r: Rect,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        suffix: &str,
    ) {
        self.number_or(r, value, range, step, suffix, "");
    }
    /// A number whose smallest value is shown as a word, if `special` is not empty.
    pub fn number_or(
        &mut self,
        r: Rect,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        suffix: &str,
        special: &'static str,
    ) {
        self.formatted_number(r, value, range, step, ("", suffix), special);
    }

    pub fn formatted_number(
        &mut self,
        r: Rect,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        (prefix, suffix): (&str, &str),
        special: &'static str,
    ) {
        let digits = if step < 0.1 {
            2
        } else if step < 1. {
            1
        } else {
            0
        };
        self.field_background(r);
        outline(self.ui, r, self.p.line);
        let field = r.with_max_x(r.right() - 16.).shrink2(vec2(5., 1.));
        let least = *range.start();
        let is_special = !special.is_empty() && *value <= least;
        self.ui
            .scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                ui.spacing_mut().interact_size = vec2(0., field.height());
                let mut number = egui::DragValue::new(value)
                    .range(range.clone())
                    .speed(step * 0.5)
                    .fixed_decimals(digits);
                if is_special {
                    number = number
                        .custom_formatter(|_, _| special.into())
                        .custom_parser(move |typed| {
                            typed
                                .trim()
                                .parse()
                                .ok()
                                .or_else(|| (typed == special).then_some(f64::from(least)))
                        });
                } else {
                    number = number.prefix(prefix).suffix(suffix);
                }
                ui.add(number);
            });
        self.arrows(r);
        for (i, d) in [step, -step].into_iter().enumerate() {
            let hitbox =
                Rect::from_min_size(r.right_top() + vec2(-17., i as f32 * 12.), vec2(16., 12.));
            if hit(self.ui, hitbox, if i == 0 { "+" } else { "−" }).clicked() {
                *value = ((*value + d).clamp(*range.start(), *range.end()) / step).round() * step;
            }
        }
    }
    pub fn spin(
        &mut self,
        r: Rect,
        value: &mut u16,
        range: std::ops::RangeInclusive<u16>,
        suffix: &str,
    ) -> bool {
        self.spin_or(r, value, range, suffix, "")
    }
    /// Like `spin`, with a word such as "off" in place of the smallest value.
    pub fn spin_or(
        &mut self,
        r: Rect,
        value: &mut u16,
        range: std::ops::RangeInclusive<u16>,
        suffix: &str,
        special: &'static str,
    ) -> bool {
        let old = *value;
        let mut number = f32::from(*value);
        self.number_or(
            r,
            &mut number,
            f32::from(*range.start())..=f32::from(*range.end()),
            1.,
            suffix,
            special,
        );
        *value = number.round() as u16;
        old != *value
    }
}

impl Sheet<'_> {
    pub fn combo(&mut self, r: Rect, names: &[&str], current: usize) -> Option<usize> {
        self.combo_with(r, names, current, |_| true)
    }

    /// Open the original's list of values without offering the ones that
    /// have no effect here. Rows outside `available` explain themselves.
    pub fn combo_with(
        &mut self,
        r: Rect,
        names: &[&str],
        current: usize,
        available: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let p = self.p;
        let note = self.note();
        let label = names.get(current).copied().unwrap_or("");
        self.readout(r, label, true);
        // An open list owns the arrow keys and Enter: neither may reach the
        // fields behind it or submit the form.
        let id = self.ui.next_auto_id();
        let row = id.with("row");
        let open = egui::Popup::is_id_open(self.ui.ctx(), id.with("popup"));
        let mut marked = if open {
            self.ui.data(|d| d.get_temp(row)).unwrap_or(current)
        } else {
            current
        };
        let mut moved = false;
        let mut chosen = false;
        if open {
            self.ui.input_mut(|i| {
                let none = egui::Modifiers::NONE;
                let down = i.count_and_consume_key(none, Key::ArrowDown);
                let up = i.count_and_consume_key(none, Key::ArrowUp);
                moved = down != up;
                marked = (marked + down)
                    .saturating_sub(up)
                    .min(names.len().saturating_sub(1));
                chosen = i.consume_key(none, Key::Enter);
            });
        }
        let response = hit(self.ui, r, label);
        if std::mem::take(&mut self.focus_combo) || response.clicked() {
            response.request_focus();
        }
        let arrows = egui::EventFilter {
            vertical_arrows: open,
            ..Default::default()
        };
        self.ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
        if response.has_focus() {
            outline(self.ui, r.with_max_y(r.top() + 23.), p.accent);
        }
        // Place the current choice over its field and keep all the rows on
        // screen. egui retains popup dismissal and keyboard navigation.
        let mut selection = (chosen && available(marked)).then_some(marked);
        let screen = self.ui.ctx().content_rect();
        let row_height = 20.;
        let height = row_height * names.len() as f32 + 2.;
        let top = (r.top() - current as f32 * row_height)
            .clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
        let edge = if p.dark { p.line } else { theme::hex(0x898989) };
        let frame = Frame::NONE.fill(p.canvas).inner_margin(Margin::same(1));
        let popup = egui::Popup::menu(&response)
            .anchor(pos2(r.left(), top))
            .align(egui::RectAlign::BOTTOM_START)
            .align_alternatives(&[])
            .frame(frame)
            .width(r.width())
            // A click on an unavailable row leaves the list open.
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width((r.width() - 2.).max(30.));
                ui.spacing_mut().item_spacing.y = 0.;
                let rows = |ui: &mut Ui| {
                    // The highlight follows whichever moved last: pointer or keys.
                    let pointer = ui.input(|i| {
                        (i.pointer.delta() != egui::Vec2::ZERO)
                            .then_some(i.pointer.hover_pos())
                            .flatten()
                    });
                    if let Some(at) = pointer.filter(|&at| ui.clip_rect().contains(at)) {
                        let row = ((at.y - ui.min_rect().top()) / row_height).floor();
                        if row >= 0. && row < names.len() as f32 {
                            marked = row as usize;
                        }
                    }
                    if chosen && available(marked) {
                        ui.close();
                    }
                    for (i, name) in names.iter().enumerate() {
                        let (row, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), row_height),
                            Sense::hover(),
                        );
                        let id = ui.next_auto_id();
                        ui.skip_ahead_auto_ids(1);
                        let item = if available(i) {
                            ui.interact(row, id, Sense::CLICK)
                        } else {
                            ui.interact(row, id, Sense::hover()).on_hover_text(note)
                        };
                        item.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, available(i), *name)
                        });
                        let hot = i == marked;
                        if hot {
                            let fill = if ui.rect_contains_pointer(row) {
                                p.selected
                            } else {
                                p.focused_selection()
                            };
                            ui.painter().rect_filled(row, 0., fill);
                        }
                        let ink = if !available(i) && i != current {
                            disabled_text(p)
                        } else if hot {
                            p.tree_ink()
                        } else {
                            p.text
                        };
                        clipped(ui, row.shrink2(vec2(5., 0.)), name, 12., ink);
                        if response.clicked() && i == current {
                            item.scroll_to_me(Some(Align::Center));
                        } else if moved && hot {
                            item.scroll_to_me(None);
                        }
                        if item.clicked() {
                            selection = Some(i);
                            ui.close();
                        }
                    }
                };
                ScrollArea::vertical()
                    .max_height((screen.height() - 2.).max(row_height))
                    .show(ui, rows);
            });
        if let Some(popup) = popup {
            self.ui.data_mut(|d| d.insert_temp(row, marked));
            // Menus and modal sheets both use Foreground. Keep the list above
            // its sheet even when a click raises a previously opened dialog.
            let sheet = self.ui.layer_id();
            if sheet.order == popup.response.layer_id.order {
                self.ui.ctx().set_sublayer(sheet, popup.response.layer_id);
            }
            let painter = self.ui.ctx().layer_painter(popup.response.layer_id);
            painter.rect_stroke(
                popup.response.rect,
                0.,
                Stroke::new(1_f32, edge),
                StrokeKind::Inside,
            );
        } else {
            self.ui.data_mut(|d| d.remove_temp::<usize>(row));
        }
        selection
    }

    /// A read-only drop-down: every value stays visible, none can be chosen.
    pub fn fixed_combo(&mut self, r: Rect, names: &[&str], current: usize) {
        self.combo_with(r, names, current, |_| false);
        self.explain(r, self.note());
    }

    pub fn choices(&mut self, y: f32, names: &[&str], current: usize) -> Option<usize> {
        let width = (self.width() + 6.) / names.len() as f32;
        let mut choice = None;
        for (i, name) in names.iter().enumerate() {
            if self.radio(
                self.row((i as f32 * width).round(), y, width - 6.),
                name,
                i == current,
                true,
            ) {
                choice = Some(i);
            }
        }
        choice
    }

    pub fn note(&self) -> &'static str {
        self.lang.pick(
            "Read-only. WindTermPlus does not implement this option.",
            "只读。WindTermPlus 暂不支持此选项。",
        )
    }

    pub fn fixed(&mut self, r: Rect, contents: &str, arrow: bool) {
        self.readout(r, contents, arrow);
        self.explain(r, self.note());
    }

    pub fn locked_radio(&mut self, r: Rect, name: &str, checked: bool, hint: &str) {
        crate::ui::icons::radio(self.ui, r, checked, Some(self.p.tool_ink()), !self.p.dark);
        label(self.ui, r.left_center() + vec2(30., 0.), name, self.p.text);
        self.explain(r, hint);
    }

    pub fn switch(&mut self, r: Rect, name: &str, value: &mut bool) {
        let response = hit(self.ui, r, name);
        if response.clicked() {
            *value = !*value;
        }
        crate::ui::icons::switch(self.ui, r, *value, self.p.dark);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, name)
        });
        response.on_hover_text(name);
    }
}
