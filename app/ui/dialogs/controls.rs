//! Compact controls shared by the session editor and preferences. All positions
//! are logical points within the scrollable page, never screen coordinates.
use super::*;
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, pos2};

pub(super) use crate::ui::icons::triangle;
pub(super) use crate::ui::widgets::mnemonic as label;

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

pub(super) fn preference_button(ui: &mut Ui, p: Palette, r: Rect, name: &str) -> Response {
    styled_button(ui, p, r, name, bevel::Style::Preference, true)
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
    let hot = enabled && (response.hovered() || response.has_focus());
    let style = if hot && style == bevel::Style::Normal {
        bevel::Style::Hover
    } else {
        style
    };
    bevel::draw(ui, r, style, p.dark);
    if response.is_pointer_button_down_on() {
        ui.painter().rect_filled(r.shrink(2.), 1., p.hover);
    }
    let color = if enabled {
        p.text
    } else if p.dark {
        Color32::from_gray(85)
    } else {
        Color32::from_gray(128)
    };
    #[cfg(target_os = "macos")]
    if !response.is_pointer_button_down_on() && bevel::label(ui, r, name, color, style, p.dark) {
        return response;
    }
    if plain.is_ascii() {
        let x = r.center().x - (plain.len() as f32 * theme::UI_ADVANCE) / 2.;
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
            label(ui, start + vec2(theme::UI_ADVANCE, 0.), &name[2..], color);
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
    rect: Rect,
}
impl<'a> Sheet<'a> {
    pub fn new(ui: &'a mut Ui, p: Palette, height: f32) -> Self {
        let size = vec2(ui.available_width(), height);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        Self {
            lang: crate::Language::current(ui.ctx()),
            ui,
            p,
            rect,
        }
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
        self.paint_check(r, name, *value, response.hovered() || response.has_focus());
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
        let at = r.left_center() + vec2(14.5, 0.);
        let response = hit(self.ui, r, &name.replace('&', ""));
        let ink = if enabled {
            self.p.text
        } else {
            self.p.text.lerp_to_gamma(self.p.canvas, 0.55)
        };
        let stroke = if !enabled {
            self.p.line
        } else if response.hovered() || response.has_focus() {
            self.p.accent
        } else {
            self.p.muted
        };
        self.ui
            .painter()
            .circle_stroke(at, 6.75, Stroke::new(0.75_f32, stroke));
        if checked {
            self.ui.painter().circle_filled(at, 4., stroke);
        }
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
        self.field_background(r);
        let hint = RichText::new(hint).color(if self.p.dark {
            self.p.line
        } else {
            self.p.muted
        });
        let field = field(val, "")
            .hint_text(hint)
            .margin(Margin::ZERO)
            .frame(false)
            .text_color(self.p.text)
            .vertical_align(Align::Center)
            .min_size(vec2(0., r.height()))
            .desired_width(r.width() - 10.);
        let edit = self.ui.put(r.shrink2(vec2(5., 0.)), field);
        if focus {
            edit.request_focus();
        }
        outline(
            self.ui,
            r,
            if edit.has_focus() || focus {
                self.p.accent
            } else {
                self.p.line
            },
        );
        edit
    }
    pub fn path(&mut self, r: Rect, val: &mut String, folder: bool) {
        self.path_with_hint(r, val, folder, "");
    }
    pub fn path_with_hint(&mut self, r: Rect, val: &mut String, folder: bool, hint: &str) {
        self.field_background(r);
        let divider = r.right() - 32.;
        let field = r.with_max_x(divider);
        self.edit(field, val, hint, false);
        self.ui.painter().rect_filled(
            field.with_min_x(divider - 1.).shrink2(vec2(0., 1.)),
            0.,
            self.p.canvas,
        );
        outline(self.ui, r, self.p.line);
        self.divider(r, divider);
        let browse = r.with_min_x(divider + 2.);
        let response = hit(self.ui, browse, self.lang.pick("Browse...", "浏览…"));
        text(
            self.ui,
            pos2(
                browse.center().x - 3. * theme::UI_ADVANCE / 2.,
                r.center().y,
            ),
            Align2::LEFT_CENTER,
            "...",
            12.,
            if response.hovered() {
                self.p.accent
            } else {
                self.p.text
            },
        );
        if response.clicked() {
            let dialog = rfd::FileDialog::new();
            let path = if folder {
                dialog.pick_folder()
            } else {
                dialog.pick_file()
            };
            if let Some(path) = path {
                *val = path.to_string_lossy().into_owned();
            }
        }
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
        triangle(
            self.ui,
            r.right_center() - vec2(9., 0.5),
            true,
            theme::hex(0x606060),
        );
    }
    pub fn inactive_field(&mut self, r: Rect, contents: &str, arrow: bool, tip: &str) {
        let r = if arrow {
            r.with_max_y(r.top() + 23.)
        } else {
            r
        };
        self.ui.painter().rect_filled(r, 0., self.p.inactive_tab);
        if arrow {
            self.arrow(r);
        }
        clipped(self.ui, r.shrink2(vec2(5., 0.)), contents, 12., self.p.text);
        self.explain(r, tip);
    }
    pub fn display_path(&mut self, r: Rect, value: &str, inactive: bool, tip: &str) {
        self.field_background(r);
        let divider = r.right() - 32.;
        let field = r.with_max_x(divider).shrink2(vec2(5., 0.));
        if inactive {
            self.ui.painter().rect_filled(r, 0., self.p.inactive_tab);
        } else {
            outline(self.ui, r, self.p.line);
        }
        clipped(
            self.ui,
            field,
            value,
            12.,
            if inactive { self.p.text } else { self.p.line },
        );
        self.divider(r, divider);
        let color = if inactive {
            self.p.muted.lerp_to_gamma(self.p.canvas, 0.45)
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
        clipped(
            self.ui,
            field.with_max_x(field.right() - if arrow { 14. } else { 0. }),
            contents,
            12.,
            self.p.text,
        );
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
        self.number_box(r, value, range, step, suffix, false);
    }
    pub fn number_box(
        &mut self,
        r: Rect,
        value: &mut f32,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        suffix: &str,
        filled: bool,
    ) {
        let digits = if step < 0.1 {
            2
        } else if step < 1. {
            1
        } else {
            0
        };
        let inset = if filled {
            self.ui
                .painter()
                .rect_filled(r.shrink2(vec2(0., 1.)), 0., self.p.inactive_tab);
            4.
        } else {
            self.field_background(r);
            outline(self.ui, r, self.p.line);
            5.
        };
        let field = r.with_max_x(r.right() - 16.).shrink2(vec2(inset, 1.));
        self.ui
            .scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                ui.spacing_mut().button_padding = egui::Vec2::ZERO;
                ui.spacing_mut().interact_size = vec2(0., field.height());
                ui.add(
                    egui::DragValue::new(value)
                        .range(range.clone())
                        .speed(step * 0.5)
                        .fixed_decimals(digits)
                        .suffix(suffix),
                );
            });
        self.arrows(if filled {
            r.with_max_x(r.right() + 1.)
        } else {
            r
        });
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
        let old = *value;
        let mut number = f32::from(*value);
        self.number(
            r,
            &mut number,
            f32::from(*range.start())..=f32::from(*range.end()),
            1.,
            suffix,
        );
        *value = number.round() as u16;
        old != *value
    }
}

impl Sheet<'_> {
    pub fn combo(&mut self, r: Rect, names: &[&str], current: usize) -> Option<usize> {
        let label = names.get(current).copied().unwrap_or("");
        self.readout(r, label, true);
        let response = hit(self.ui, r, label);
        if response.hovered() || response.has_focus() {
            outline(self.ui, r, self.p.muted);
        }
        // Place the current choice over its field and keep all the rows on
        // screen. egui retains popup dismissal and keyboard navigation.
        let mut selection = None;
        let screen = self.ui.ctx().content_rect();
        let row_height = 20.;
        let height = row_height * names.len() as f32 + 2.;
        let top = (r.top() - current as f32 * row_height)
            .clamp(screen.top(), (screen.bottom() - height).max(screen.top()));
        let frame = Frame::NONE
            .fill(self.p.canvas)
            .stroke(Stroke::new(1_f32, self.p.line));
        egui::Popup::menu(&response)
            .anchor(pos2(r.left(), top))
            .align(egui::RectAlign::BOTTOM_START)
            .align_alternatives(&[])
            .frame(frame)
            .width(r.width())
            .show(|ui| {
                ui.set_width((r.width() - 2.).max(30.));
                ui.spacing_mut().item_spacing.y = 0.;
                for (i, name) in names.iter().enumerate() {
                    let (row, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), row_height),
                        Sense::hover(),
                    );
                    let item = hit(ui, row, name);
                    let hot = item.hovered() || item.has_focus();
                    if hot || i == current {
                        ui.painter().rect_filled(
                            row,
                            0.,
                            if hot { self.p.accent } else { self.p.selected },
                        );
                    }
                    clipped(
                        ui,
                        row.shrink2(vec2(5., 0.)),
                        name,
                        12.,
                        if hot { self.p.on_accent } else { self.p.text },
                    );
                    if item.clicked() {
                        selection = Some(i);
                        ui.close();
                    }
                }
            });
        selection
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
        let at = r.left_center() + vec2(14.5, 0.);
        self.ui
            .painter()
            .circle_stroke(at, 6.75, Stroke::new(0.75_f32, self.p.muted));
        if checked {
            self.ui.painter().circle_filled(at, 4., self.p.muted);
        }
        label(self.ui, r.left_center() + vec2(30., 0.), name, self.p.text);
        self.explain(r, hint);
    }

    pub fn switch(&mut self, r: Rect, name: &str, value: &mut bool) {
        let response = hit(self.ui, r, name);
        if response.clicked() {
            *value = !*value;
        }
        self.paint_switch(r, *value);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, name)
        });
        response.on_hover_text(name);
    }
    pub fn paint_switch(&self, r: Rect, on: bool) {
        let track = Rect::from_center_size(r.left_center() + vec2(16., 0.), vec2(32., 16.));
        self.ui
            .painter()
            .rect_filled(track, 8., if on { self.p.accent } else { self.p.line });
        self.ui.painter().circle_filled(
            track.center() + vec2(if on { 8. } else { -8. }, 0.),
            6.,
            Color32::WHITE,
        );
    }
}

/// Shared header, separator and action bar for two-column property sheets.
pub(super) fn property_table(
    s: &Sheet<'_>,
    table: Rect,
    edge: f32,
    titles: [&str; 2],
    reorder: bool,
) -> Rect {
    let p = s.ui.painter();
    let head = table.with_max_y(table.top() + 21.);
    let foot = table.with_min_y(table.bottom() - 20.);
    if s.p.dark {
        // Thin header highlight, shadow and recessed column separator.
        let mut top = head.top() + 1.;
        for (height, level) in [
            (0.5, 62),
            (3., 36),
            (4., 35),
            (11., 34),
            (1., 20),
            (0.5, 33),
        ] {
            let strip =
                Rect::from_min_size(egui::pos2(head.left(), top), vec2(head.width(), height));
            p.rect_filled(strip, 0., egui::Color32::from_gray(level));
            top += height;
        }
        for (dx, level) in [(-1.5, 60), (-0.5, 29)] {
            p.rect_filled(
                Rect::from_min_size(head.left_top() + vec2(edge + dx, 1.), vec2(1., 18.5)),
                0.,
                egui::Color32::from_gray(level),
            );
        }
    } else {
        p.rect_filled(head, 0., s.p.inactive_tab);
        p.vline(
            table.left() + edge,
            head.y_range(),
            Stroke::new(1_f32, s.p.line),
        );
    }
    controls::outline(s.ui, table, s.p.line);
    p.hline(
        table.x_range(),
        foot.top() - 0.5,
        Stroke::new(1_f32, s.p.line),
    );
    label(s.ui, head.left_top() + vec2(3., 11.), titles[0], s.p.text);
    label(
        s.ui,
        head.left_top() + vec2(edge + 3., 11.),
        titles[1],
        s.p.text,
    );

    let ink = if reorder {
        s.p.text
    } else {
        s.p.text.lerp_to_gamma(s.p.canvas, 0.57)
    };
    for i in 0..if reorder { 4 } else { 2 } {
        let center = foot.left_center() + vec2(10.5 + i as f32 * 19., -0.5);
        if i < 2 {
            p.line_segment(
                [center - vec2(4., 0.), center + vec2(4., 0.)],
                Stroke::new(1_f32, s.p.muted),
            );
            if i == 0 {
                p.line_segment(
                    [center - vec2(0., 4.), center + vec2(0., 4.)],
                    Stroke::new(1_f32, s.p.muted),
                );
            }
        } else {
            let dy = if i == 2 { -2. } else { 2. };
            p.add(egui::Shape::convex_polygon(
                vec![
                    center + vec2(-4., -dy),
                    center + vec2(4., -dy),
                    center + vec2(0., dy),
                ],
                s.p.muted,
                Stroke::NONE,
            ));
        }
    }
    label(
        s.ui,
        foot.right_center() - vec2(53.125, 0.5),
        s.lang.pick("&Modify", "修改"),
        ink,
    );
    foot
}
