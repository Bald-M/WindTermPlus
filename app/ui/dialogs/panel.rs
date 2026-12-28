//! Rounded, titleless sheets and the session window share a continuous
//! outer curve, including where a protocol tab meets the window edge.
use super::SessionEdit;
use eframe::egui::{self, Color32, ColorImage, Rect, Shape, Ui, pos2};

const RADIUS: f32 = 12.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Preferences,
    /// A sheet over another panel, which cannot be resized.
    Nested,
    Window,
    Sheet,
}

/// Both themes keep about 40% of the workbench color. The two passes
/// reproduce the intermediate eight-bit rounding on each display.
pub(super) fn backdrop(scale: f32) -> [Color32; 2] {
    if scale == 2. {
        [
            Color32::from_white_alpha(128),
            Color32::from_black_alpha(51),
        ]
    } else if scale == 1. {
        // These premultiplied grays preserve the panel, address field and
        // toolbar shades together, including the 51 to 123 transition.
        [
            Color32::from_rgba_premultiplied(79, 79, 79, 92),
            Color32::from_rgba_premultiplied(53, 53, 53, 96),
        ]
    } else {
        [
            Color32::from_rgba_premultiplied(102, 102, 102, 153),
            Color32::TRANSPARENT,
        ]
    }
}

impl Style {
    pub(super) fn session(mode: &SessionEdit) -> Self {
        match mode {
            SessionEdit::New => Self::Window,
            _ => Self::Sheet,
        }
    }

    fn edge(self, ui: &Ui) -> Edge {
        if self == Self::Sheet && ui.visuals().dark_mode && ui.ctx().pixels_per_point() > 1. {
            Edge::Outlined
        } else {
            Edge::Plain
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    Open,
    Square,
    Plain,
    Title,
    Grip,
    Outlined,
}

// A8 strikes use four row-major quadrants in top-left, top-right,
// bottom-left, bottom-right order, with the outer pixel first. Keeping
// the sampling directions separate preserves the fractional edge at
// each tangent. The coverage includes the rim, as the compositor shows it.
// The sheet mask also includes the shadow next to the curve. It was measured
// against the header of a saved session and matches that corner exactly, while
// the layered masks can differ by a few levels there.
const RIM: u8 = 26;

fn corner(side: usize, fill: Color32, edge: Edge, right: bool, bottom: bool) -> ColorImage {
    const SMALL: &[u8; 4 * 12 * 12] = include_bytes!("../../../assets/ui/corners-12.a8");
    const RETINA: &[u8; 4 * 24 * 24] = include_bytes!("../../../assets/ui/corners-24.a8");
    const SHEET: &[u8; 4 * 24 * 24] = include_bytes!("../../../assets/ui/sheet-24.a8");
    let outlined = edge == Edge::Outlined && side == 24;
    let masks: &[u8] = if outlined {
        SHEET
    } else if side == 12 {
        SMALL
    } else {
        RETINA
    };
    let start = (2 * usize::from(bottom) + usize::from(right)) * side * side;
    let shadow = if outlined {
        Color32::from_black_alpha(if bottom { 24 } else { 4 })
    } else {
        Color32::TRANSPARENT
    };
    let rim = fill.blend(Color32::from_white_alpha(RIM));
    let (strokes, _) = frame_masks(side);
    let mut image = ColorImage::filled([side, side], Color32::TRANSPARENT);
    for (i, &alpha) in masks[start..start + side * side].iter().enumerate() {
        let (x, y) = (i % side, i / side);
        let ink = if outlined && (x == 0 || y == 0) {
            rim
        } else if edge == Edge::Title {
            title_gloss(fill, side, x, y)
        } else if edge == Edge::Grip {
            grip_dot(fill, x * 12 / side, y * 12 / side)
        } else {
            fill
        };
        image.pixels[i] = if outlined {
            shadow.blend(ink.gamma_multiply_u8(alpha))
        } else {
            let light = Color32::from_white_alpha(RIM).gamma_multiply_u8(strokes[i]);
            let light = Color32::from_white_alpha(light.a().min(alpha));
            ink.gamma_multiply_u8(alpha - light.a()) + light
        };
    }
    image
}

// The rim just inside the curve, then the dark contour with one point of
// margin outside it. Only the contour outside the panel is visible.
fn frame_masks(side: usize) -> (&'static [u8], &'static [u8]) {
    const SMALL: &[u8; 12 * 12 + 13 * 13] = include_bytes!("../../../assets/ui/rim-12.a8");
    const RETINA: &[u8; 24 * 24 + 26 * 26] = include_bytes!("../../../assets/ui/rim-24.a8");
    let data: &[u8] = if side == 12 { SMALL } else { RETINA };
    data.split_at(side * side)
}

/// Opacity, blur and downward offset of the native window shadow.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shadow {
    Window,
    Sheet,
    Inactive,
}

// Points kept outside and inside each edge of the shadow texture. Beyond
// them the blur is transparent or constant, so the middle can stretch.
const SPREAD: f32 = 74.;
const INSET: f32 = 78.;

impl Shadow {
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            Self::Window => (102., 20., 18.),
            Self::Sheet => (64., 20., 18.),
            Self::Inactive => (64., 12., 8.),
        }
    }

    // A Gaussian blur of the window plus the contour that follows its edge.
    fn image(self, scale: usize) -> ColorImage {
        let (opacity, blur, offset) = self.metrics();
        let s = scale as f32;
        let (outer, half) = ((SPREAD * s) as usize, ((SPREAD + INSET) * s) as usize);
        let side = 2 * half + 1;
        // Integrate the kernel across each pixel, from the outside in.
        let ramp = |shift: f32| {
            let mut sum = 0.;
            let mut values = Vec::with_capacity(half + 1);
            for i in -(outer as i32)..=half as i32 {
                let z = (i as f32 - SPREAD * s - shift * s) / (blur * s);
                sum += (-0.5 * z * z).exp() / (blur * s * std::f32::consts::TAU.sqrt());
                if i >= 0 {
                    values.push(sum);
                }
            }
            values
        };
        let (across, top, bottom) = (ramp(0.), ramp(offset), ramp(-offset));
        let (_, contour) = frame_masks(12 * scale);
        let cells = 13 * scale;
        let first = outer - scale;
        let strength = if self == Self::Inactive { 0.91 } else { 1. };
        let mut image = ColorImage::filled([side, side], Color32::TRANSPARENT);
        for (y, row) in image.pixels.chunks_exact_mut(side).enumerate() {
            let v = y.min(side - 1 - y);
            let down = if y <= half { top[v] } else { bottom[v] };
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = x.min(side - 1 - x);
                let soft = opacity * across[u] * down;
                let line = match (u.checked_sub(first), v.checked_sub(first)) {
                    (Some(a), Some(b)) => contour[b.min(cells - 1) * cells + a.min(cells - 1)],
                    _ => 0,
                };
                let line = f32::from(line) / 255. * strength;
                let alpha = soft + (255. - soft) * line;
                // The native tail ends before its last half level.
                if alpha >= 0.75 {
                    *pixel = Color32::from_black_alpha(alpha.round() as u8);
                }
            }
        }
        image
    }
}

/// The system draws this shadow around its own windows. Here it falls on
/// the workbench, so the viewport clips whatever extends past the client area.
pub(super) fn shadow(ui: &Ui, rect: Rect, style: Style) -> Shape {
    let focused = ui.input(|i| i.focused);
    let kind = match style {
        _ if !focused => Shadow::Inactive,
        Style::Window => Shadow::Window,
        Style::Preferences | Style::Nested | Style::Sheet => Shadow::Sheet,
    };
    let scale = if ui.ctx().pixels_per_point() <= 1. {
        1
    } else {
        2
    };
    let id = egui::Id::new(("panel-shadow", kind, scale));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let handle = ui.ctx().load_texture(
                "panel shadow",
                kind.image(scale),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|d| d.insert_temp(id, handle.clone()));
            handle
        });
    // An outlined corner already contains the shadow beneath its curve.
    let hollow = style.edge(ui) == Edge::Outlined;
    let size = texture.size_vec2() / scale as f32;
    let slices = |min: f32, max: f32, size: f32| {
        let inset = INSET.min((max - min) / 2.);
        let near = SPREAD + inset;
        [
            (min - SPREAD, 0.),
            (min, SPREAD / size),
            (min + inset, near / size),
            (max - inset, 1. - near / size),
            (max, 1. - SPREAD / size),
            (max + SPREAD, 1.),
        ]
    };
    let across = slices(rect.left(), rect.right(), size.x);
    let down = slices(rect.top(), rect.bottom(), size.y);
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for (row, y) in down.windows(2).enumerate() {
        for (col, x) in across.windows(2).enumerate() {
            let inside = (1..4).contains(&row) && (1..4).contains(&col);
            if (inside && hollow) || (row == 2 && col == 2) {
                continue;
            }
            mesh.add_rect_with_uv(
                Rect::from_min_max(pos2(x[0].0, y[0].0), pos2(x[1].0, y[1].0)),
                Rect::from_min_max(pos2(x[0].1, y[0].1), pos2(x[1].1, y[1].1)),
                Color32::WHITE,
            );
        }
    }
    Shape::mesh(mesh)
}

fn title_gloss(fill: Color32, side: usize, x: usize, y: usize) -> Color32 {
    if side == 12 && fill == INACTIVE_TITLE[0] {
        return if y == 0 { INACTIVE_LINE } else { fill };
    }
    if side == 12 {
        return match (x, y) {
            (_, 0) => Color32::from_rgb(244, 245, 243),
            (6, 1) => Color32::from_rgb(242, 242, 240),
            (4, 2) => Color32::from_rgb(241, 242, 240),
            _ => fill,
        };
    }
    const GLOSS: &[u8; 24 * 24] = include_bytes!("../../../assets/ui/gloss-24.a8");
    fill.blend(Color32::from_white_alpha(GLOSS[y * side + x]))
}

// An inactive title bar is opaque. Its two display scales differ by a level.
const INACTIVE_TITLE: [Color32; 2] = [
    Color32::from_rgb(232, 231, 230),
    Color32::from_rgb(231, 230, 230),
];
const INACTIVE_LINE: Color32 = Color32::from_rgb(237, 237, 236);

fn title_fill(small: bool, focused: bool) -> Color32 {
    if !focused {
        INACTIVE_TITLE[usize::from(!small)]
    } else if small {
        Color32::from_rgb(240, 241, 239)
    } else {
        Color32::from_rgb(240, 240, 238)
    }
}

const TITLE_TINT: Color32 = Color32::from_rgb(239, 241, 239);

// The compositor draws the title in translucent black on a half-float
// surface. Quantize in that space before storing the final 8-bit color.
#[cfg(target_os = "macos")]
pub(super) fn title_image(
    label: &str,
    scale: usize,
    dark: bool,
    focused: bool,
) -> Option<ColorImage> {
    use crate::ui::core_text::window_title;
    use half::f16;
    let mut image = window_title(label, scale, false)?;
    let fill = title_fill(scale == 1, focused);
    if !focused {
        // Two faint strikes overlap: one with white and one with black ink.
        let light = window_title(label, scale, true)?;
        let (wide, narrow) = if scale == 1 {
            (0.134, 0.119)
        } else {
            (0.22, 0.031)
        };
        for (pixel, light) in image.pixels.iter_mut().zip(light.pixels) {
            let ink = wide * f32::from(light.a()) + narrow * f32::from(pixel.a());
            if ink > 0. {
                let channel = |v: u8| (f32::from(v) * (1. - ink / f32::from(fill.r()))).round();
                let [r, g, b, _] = fill.to_array().map(|v| channel(v) as u8);
                *pixel = Color32::from_rgb(r, g, b);
            }
        }
        return Some(image);
    }
    let width = image.width();
    for (row, line) in image.pixels.chunks_mut(width).enumerate() {
        let bg = if scale == 1 && row < 12 {
            TITLE_TINT
        } else {
            fill
        };
        for pixel in line.iter_mut().filter(|p| p.a() != 0) {
            let a = f32::from(pixel.a());
            // The 70% title ink rounds upward except for the light 1x
            // material. Use the non-dithered strike for stable output.
            let opacity = if scale == 1 && !dark {
                ((a * 179. + 1.) / 255.).floor()
            } else {
                (a * 179. / 255.).ceil()
            };
            let factor = f16::ONE - f16::from_f32(opacity / 255.);
            let channel = |v: u8| {
                let value = f16::from_f32(f32::from(v) / 255.) * factor;
                (value.to_f32() * 255.).round() as u8
            };
            *pixel = Color32::from_rgb(channel(bg.r()), channel(bg.g()), channel(bg.b()));
        }
    }
    Some(image)
}

// The new-session window has a system title bar above the protocol tabs.
// Keep the top highlight clipped to the same curve as the sheet.
pub(super) fn title_bar(ui: &Ui, rect: Rect) {
    let small = ui.ctx().pixels_per_point() <= 1.;
    let focused = ui.input(|i| i.focused);
    let fill = title_fill(small, focused);
    let split = rect.top() + RADIUS;
    let painter = ui.painter();
    painter.add(strip(
        ui,
        rect.with_max_y(split),
        fill,
        [Edge::Title; 2],
        false,
    ));
    painter.rect_filled(rect.with_min_y(split), 0., fill);
    let line = rect
        .shrink2(egui::vec2(RADIUS, 0.))
        .with_max_y(rect.top() + 1.);
    if small && !focused {
        painter.rect_filled(line, 0., INACTIVE_LINE);
    } else if small && rect.width() > 144. {
        // At 1x the tinted band curves around the title's lower inset.
        let band = rect.shrink2(egui::vec2(48., 0.));
        painter.rect_filled(band, 0., TITLE_TINT);
        let inset = rect.shrink2(egui::vec2(64., 0.));
        let mut y = split;
        for x in [8., 6., 5., 4., 3., 2., 1., 1.] {
            let row = inset.with_min_y(y).with_max_y(y + 1.);
            painter.rect_filled(row.shrink2(egui::vec2(x, 0.)), 0., fill);
            y += 1.;
        }
        painter.rect_filled(inset.with_min_y(y), 0., fill);
        painter.rect_filled(line, 0., Color32::from_rgb(244, 245, 243));
        painter.rect_filled(
            line.shrink2(egui::vec2(36., 0.)),
            0.,
            Color32::from_rgb(243, 245, 243),
        );
        // Slightly cooler bands at each end of the one-pixel highlight.
        for (offset, red) in [(19., 244), (70., 243)] {
            for x in [rect.left() + offset, rect.right() - offset - 13.] {
                let band = line.with_min_x(x).with_max_x(x + 13.);
                painter.rect_filled(band, 0., Color32::from_rgb(red, 244, 243));
            }
        }
    } else {
        painter.rect_filled(line, 0., fill.blend(Color32::from_white_alpha(64)));
        painter.rect_filled(
            line.with_max_y(rect.top() + 0.5),
            0.,
            if focused {
                Color32::from_rgb(248, 248, 247)
            } else {
                Color32::from_gray(244)
            },
        );
    }
}

// The embossed handle is clipped by the same coverage as the panel.
fn grip_dot(fill: Color32, x: usize, y: usize) -> Color32 {
    if x / 3 + y / 3 > 3 || x.is_multiple_of(3) || y.is_multiple_of(3) {
        fill
    } else if x % 3 == 2 && y % 3 == 2 {
        Color32::from_gray(186)
    } else {
        Color32::from_gray(243)
    }
}

fn cap(ui: &Ui, rect: Rect, fill: Color32, edge: Edge, right: bool, bottom: bool) -> Shape {
    let side = if ui.ctx().pixels_per_point() <= 1. {
        12
    } else {
        24
    };
    let id = egui::Id::new(("panel-corner", side, fill, edge, right, bottom));
    let handle = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let handle = ui.ctx().load_texture(
                "panel corner",
                corner(side, fill, edge, right, bottom),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|d| d.insert_temp(id, handle.clone()));
            handle
        });
    let (u, v) = (u8::from(right) as f32, u8::from(bottom) as f32);
    let uv = Rect::from_min_max(pos2(u, v), pos2(1. - u, 1. - v));
    Shape::image(handle.id(), rect, uv, Color32::WHITE)
}

fn strip(ui: &Ui, rect: Rect, fill: Color32, edges: [Edge; 2], bottom: bool) -> Shape {
    let width = RADIUS.min(rect.width() / 2.);
    let mut parts = vec![Shape::rect_filled(
        rect.shrink2(egui::vec2(width, 0.)),
        0.,
        fill,
    )];
    for (i, edge) in edges.into_iter().enumerate() {
        let right = i == 1;
        let r = if right {
            rect.with_min_x(rect.right() - width)
        } else {
            rect.with_max_x(rect.left() + width)
        };
        match edge {
            Edge::Open => {}
            Edge::Square => parts.push(Shape::rect_filled(r, 0., fill)),
            _ => parts.push(cap(ui, r, fill, edge, right, bottom)),
        }
    }
    Shape::Vec(parts)
}

// A header owns its top corners. Don't composite a second copy of the
// frame underneath the translucent boundary.
pub(super) fn background(ui: &Ui, rect: Rect, fill: Color32, style: Style) -> Shape {
    let edge = style.edge(ui);
    let top = if matches!(style, Style::Preferences | Style::Nested) {
        edge
    } else {
        Edge::Open
    };
    let lower_right = match (ui.visuals().dark_mode, style) {
        (false, Style::Window | Style::Preferences) => Edge::Grip,
        _ => edge,
    };
    Shape::Vec(vec![
        strip(
            ui,
            rect.with_max_y(rect.top() + RADIUS),
            fill,
            [top; 2],
            false,
        ),
        Shape::rect_filled(rect.shrink2(egui::vec2(0., RADIUS)), 0., fill),
        strip(
            ui,
            rect.with_min_y(rect.bottom() - RADIUS),
            fill,
            [edge, lower_right],
            true,
        ),
    ])
}

/// Size belongs to this dialog, never to the saved settings. Keep the
/// requested size even when a small host temporarily clips the window.
pub(in crate::ui) struct PanelSize {
    pub requested: egui::Vec2,
    pub expanded: bool,
    minimum: egui::Vec2,
    margins: egui::Vec2,
    drag_start: Option<egui::Vec2>,
}

impl PanelSize {
    pub(super) fn session() -> Self {
        let size = egui::vec2(640., 636.);
        Self {
            requested: size,
            minimum: size,
            margins: egui::vec2(6., 23.),
            expanded: false,
            drag_start: None,
        }
    }

    pub(in crate::ui) fn preferences(lang: crate::Language) -> Self {
        Self {
            requested: egui::vec2(
                if lang == crate::Language::English {
                    604.
                } else {
                    576.
                },
                570.,
            ),
            minimum: egui::vec2(576., 570.),
            margins: egui::vec2(14., 38.),
            expanded: false,
            drag_start: None,
        }
    }

    pub fn visible(&self, viewport: egui::Vec2) -> egui::Vec2 {
        let limit = viewport - self.margins;
        if self.expanded {
            limit
        } else {
            self.requested.min(limit)
        }
    }

    pub(super) fn resize(&mut self, ui: &mut Ui, bounds: Rect) {
        let handle = Rect::from_min_max(bounds.max - egui::Vec2::splat(9.), bounds.max);
        let response = ui
            .interact(handle, ui.id().with("resize"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
        let Some(delta) = response.total_drag_delta() else {
            self.drag_start = None;
            return;
        };
        // Work from the requested size at press time. The layout bounds can
        // fluctuate with a validation message. Both sides of the modal move.
        let viewport = ui.ctx().content_rect().size();
        let limit = viewport - self.margins;
        let start = *self.drag_start.get_or_insert(if self.expanded {
            limit.max(self.minimum)
        } else {
            self.requested
        });
        let visible = start.min(limit);
        let next = (visible + 2. * delta).max(self.minimum).min(limit);
        if next != self.visible(viewport) {
            // A horizontal drag in a short window must not persist its clipped
            // height. Keep the requested size on each unchanged axis.
            self.requested = start;
            for axis in 0..2 {
                if next[axis] != visible[axis] {
                    self.requested[axis] = next[axis];
                }
            }
            self.expanded = false;
            ui.ctx().request_repaint();
        }
    }
}

/// Dim a panel in the same way as the window behind it.
pub(super) fn dim(ui: &Ui, rect: Rect) {
    for color in backdrop(ui.ctx().pixels_per_point()) {
        ui.painter().rect_filled(rect, 8.5, color);
    }
}

pub(super) fn header(ui: &Ui, rect: Rect, fill: Color32, left: bool, right: bool, style: Style) {
    let split = rect.top() + RADIUS;
    ui.painter().rect_filled(rect.with_min_y(split), 0., fill);
    let edges = [left, right].map(|rounded| {
        if rounded {
            style.edge(ui)
        } else {
            Edge::Square
        }
    });
    ui.painter()
        .add(strip(ui, rect.with_max_y(split), fill, edges, false));
}

// A one-device-pixel stroke. The native 8-bit rim uses a 32-pixel
// dither period along the three edges that cross a lighter tab.
// Modulate opacity, keeping the premultiplied highlight constant.
fn rim_texture(ui: &Ui) -> egui::TextureHandle {
    let key = egui::Id::new("sheet rim");
    if let Some(handle) = ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return handle;
    }
    let mut tile = ColorImage::filled([32, 32], Color32::from_white_alpha(RIM));
    let low = Color32::from_rgba_premultiplied(26, 26, 26, 28);
    for x in [2, 12, 27] {
        tile[(x, 0)] = low;
    }
    for y in [15, 25, 28] {
        tile[(0, y)] = low;
    }
    for y in [2, 4, 30, 31] {
        tile[(31, y)] = low;
    }
    let handle = ui
        .ctx()
        .load_texture("sheet rim", tile, egui::TextureOptions::NEAREST_REPEAT);
    ui.data_mut(|d| d.insert_temp(key, handle.clone()));
    handle
}

pub(super) fn rim(ui: &Ui, rect: Rect) {
    let texture = rim_texture(ui);
    let h = rect.shrink2(egui::vec2(RADIUS, 0.));
    let v = rect.shrink2(egui::vec2(0., RADIUS));
    let line = 1. / ui.ctx().pixels_per_point();
    let uv = |p: egui::Pos2| ((p - rect.min) / (32. * line)).to_pos2();
    for r in [
        h.with_max_y(h.top() + line),
        h.with_min_y(h.bottom() - line),
        v.with_max_x(v.left() + line),
        v.with_min_x(v.right() - line),
    ] {
        ui.painter().image(
            texture.id(),
            r,
            Rect::from_min_max(uv(r.min), uv(r.max)),
            Color32::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_highlight_follows_the_continuous_top_edge() {
        let fill = Color32::from_rgb(240, 240, 238);
        let cap = corner(24, fill, Edge::Title, false, false);
        assert_eq!(cap[(0, 0)], Color32::TRANSPARENT);
        assert_eq!(cap[(15, 1)], Color32::from_rgb(248, 248, 247));
        assert_eq!(cap[(6, 6)], Color32::from_rgb(246, 246, 244));
        assert_eq!(cap[(18, 10)], fill);
    }

    #[test]
    fn native_curve_is_transparent_outside_and_continuous_at_the_tangent() {
        for side in [12, 24] {
            let mask = corner(side, Color32::WHITE, Edge::Plain, false, false);
            assert_eq!(mask[(0, 0)], Color32::TRANSPARENT);
            assert_eq!(mask[(side - 1, side - 1)], Color32::WHITE);
            for row in mask.pixels.chunks(side) {
                assert!(row.windows(2).all(|v| v[0].a() <= v[1].a()));
            }
        }
        let retina = corner(24, Color32::WHITE, Edge::Plain, false, false);
        assert_eq!(retina[(14, 0)].a(), 10);
        assert_eq!(retina[(0, 14)].a(), 10);
        assert_eq!(retina[(7, 4)].a(), 116);
        assert_eq!(retina[(17, 0)].a(), 141);
        assert_eq!(retina[(0, 17)].a(), 133);
    }

    #[test]
    fn backdrop_preserves_the_native_tones_at_each_scale() {
        for (scale, samples) in [
            (1., [(28, 113), (68, 129), (236, 196), (255, 204)]),
            (2., [(28, 114), (51, 122), (236, 197), (255, 204)]),
        ] {
            for (base, expected) in samples {
                let [wash, veil] = backdrop(scale);
                let color = Color32::from_gray(base).blend(wash).blend(veil);
                assert_eq!(color.r(), expected, "{base} at {scale}x");
            }
        }
    }

    #[test]
    fn standard_density_backdrop_keeps_address_and_tool_edges() {
        let [wash, veil] = backdrop(1.);
        for (base, shade) in [(51, 123), (96, 140), (135, 156), (161, 166), (187, 177)] {
            let tone = Color32::from_gray(base).blend(wash).blend(veil);
            assert_eq!(tone.r(), shade, "base {base}");
        }
    }

    #[test]
    fn resize_grip_is_embossed_inside_the_curve() {
        for scale in [1, 2] {
            let corner = corner(12 * scale, Color32::from_gray(236), Edge::Grip, true, true);
            assert_eq!(corner[(0, 0)], Color32::TRANSPARENT);
            assert_eq!(corner[(2 * scale, 11 * scale)], Color32::from_gray(186));
            assert_eq!(corner[(2 * scale, 10 * scale)], Color32::from_gray(243));
            assert_eq!(corner[(8 * scale, 8 * scale)], Color32::from_gray(236));
            assert_eq!(corner[(8 * scale, 5 * scale)], Color32::from_gray(186));
        }
    }

    #[test]
    fn dark_sheet_has_a_fine_rim_and_a_stronger_lower_shadow() {
        let backdrop = Color32::from_gray(114);
        let sample = |bottom, x, y| {
            let fill = Color32::from_gray(if bottom { 28 } else { 51 });
            backdrop
                .blend(corner(24, fill, Edge::Outlined, false, bottom)[(x, y)])
                .r()
        };
        assert!(sample(true, 0, 0) < sample(false, 0, 0));
        assert!(sample(false, 8, 3).abs_diff(82) <= 4);
        assert!(sample(true, 8, 3).abs_diff(71) <= 4);
        assert_eq!(sample(false, 23, 0), 72);
        assert_eq!(sample(true, 23, 0), 51);
        assert_eq!(sample(true, 18, 18), 28);
        assert_eq!(sample(false, 12, 0), 99);
        assert_eq!(sample(true, 7, 5), 41);
    }

    // Alpha sampled from the original's window captures, midway along the
    // left, top and bottom edges, in device pixels away from the window.
    #[test]
    fn shadow_follows_the_native_falloff_in_each_window_state() {
        type Sample = (usize, [f32; 3]);
        let cases: [(Shadow, usize, &[Sample]); 4] = [
            (
                Shadow::Window,
                2,
                &[
                    (0, [89., 62.9, 115.]),
                    (1, [59.2, 28.4, 89.9]),
                    (10, [40., 12.1, 74.9]),
                    (40, [15.6, 3.1, 45.8]),
                ],
            ),
            (
                Shadow::Sheet,
                2,
                &[
                    (0, [74., 57.1, 89.8]),
                    (10, [25.4, 8.1, 46.7]),
                    (40, [9.8, 1.9, 28.9]),
                ],
            ),
            (
                Shadow::Inactive,
                2,
                &[
                    (0, [69.8, 56.7, 82.8]),
                    (10, [21.1, 8.8, 37.9]),
                    (40, [3.1, 0., 10.1]),
                ],
            ),
            (
                Shadow::Window,
                1,
                &[(0, [76.8, 48.8, 105.9]), (10, [29.8, 8., 66.1])],
            ),
        ];
        for (kind, scale, samples) in cases {
            let image = kind.image(scale);
            let middle = image.width() / 2;
            let edge = SPREAD as usize * scale;
            for &(distance, expected) in samples {
                let near = edge - 1 - distance;
                let far = image.width() - 1 - near;
                let alphas = [(near, middle), (middle, near), (middle, far)];
                for (at, native) in alphas.into_iter().zip(expected) {
                    let alpha = f32::from(image[at].a());
                    assert!(
                        (alpha - native).abs() <= 2.5,
                        "{scale}x, {distance} px at {at:?}: {alpha} against {native}"
                    );
                }
            }
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn an_inactive_title_has_faint_ink() {
        for scale in [1, 2] {
            let darkest = |focused| {
                let image = title_image("New Session", scale, true, focused).unwrap();
                let ink = image.pixels.iter().filter(|p| p.a() != 0);
                ink.map(|p| p.r()).min().unwrap()
            };
            assert!(darkest(false).abs_diff(167) <= 2, "{scale}x");
            assert!(darkest(true) < 80);
        }
    }
}
