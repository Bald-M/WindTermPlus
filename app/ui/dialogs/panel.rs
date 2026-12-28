//! Rounded, titleless sheets and the session window share a continuous
//! outer curve, including where a protocol tab meets the window edge.
use super::{Palette, SessionEdit};
use eframe::egui::{self, Color32, ColorImage, Rect, Shape, Ui, pos2};

const RADIUS: f32 = 12.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Preferences,
    /// A sheet over another panel, which cannot be resized.
    Nested,
    Window,
    Sheet,
    Outlined,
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

// Sample the canvas, adjacent surface, antialiased connector and toolbar text.
type BackdropTones = [u8; 4];

fn dimmed_tones(p: Palette, scale: f32) -> BackdropTones {
    let [wash, veil] = backdrop(scale);
    // The light address field is white, the same as the terminal.
    let (surface, connector) = if p.dark { (p.field, 63) } else { (p.panel, 96) };
    let tones = [p.canvas, surface, Color32::from_gray(connector), p.text];
    tones.map(|tone| tone.blend(wash).blend(veil).r())
}

impl Style {
    pub(super) fn session(mode: &SessionEdit, dark: bool, scale: f32) -> Self {
        match mode {
            SessionEdit::New => Self::Window,
            SessionEdit::Saved(_) if dark && scale > 1. => Self::Outlined,
            _ => Self::Sheet,
        }
    }

    fn edge(self, ui: &Ui) -> Edge {
        match self {
            Self::Window => Edge::Plain,
            Self::Outlined => Edge::Outlined,
            Self::Preferences | Self::Nested | Self::Sheet => {
                let p = Palette::new(ui.visuals().dark_mode);
                Edge::Dimmed(dimmed_tones(p, ui.ctx().pixels_per_point()))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    Open,
    Square,
    Plain,
    Title,
    Dimmed(BackdropTones),
    Grip(Option<BackdropTones>),
    Outlined,
}

// Model the half-float window surface. The background is attenuated
// before the compositor adds the covered foreground and quantizes again.
#[cfg(target_os = "macos")]
fn composite(ink: u8, alpha: u8, base: u8) -> u16 {
    use half::f16;
    let half = |v| f16::from_f32(v).to_f32();
    let unit = |v: u8| half(f32::from(v) / 255.);
    let a = unit(alpha);
    let bg = half(unit(base) * (1. - a));
    (half(unit(ink) * a + bg) * 255.).round() as u16
}

#[cfg(not(target_os = "macos"))]
fn composite(ink: u8, alpha: u8, base: u8) -> u16 {
    let a = u16::from(alpha);
    (u16::from(ink) * a + u16::from(base) * (255 - a) + 127) / 255
}

// The GPU rounds the premultiplied foreground and background separately.
// Preserve the canvas first, then the adjacent surface. For equal total
// toolbar error, prefer the coverage that keeps the connector edge intact.
fn dimmed_pixel(ink: Color32, alpha: u8, tones: BackdropTones) -> Color32 {
    if alpha == 0 || alpha == 255 {
        return ink.gamma_multiply_u8(alpha);
    }
    debug_assert!(ink.r() == ink.g() && ink.g() == ink.b());
    let background = |tone: u8, a: u8| u16::from(tone) * u16::from(255 - a);
    let target = tones.map(|tone| composite(ink.r(), alpha, tone));
    // Limit the change in coverage to 6/255.
    let best = (alpha.saturating_sub(6)..=alpha.saturating_add(6))
        .filter_map(|a| {
            let bg = tones.map(|tone| (background(tone, a) + 127) / 255);
            let value = target[0].checked_sub(bg[0])?;
            let [surface, edge, stroke] = [1, 2, 3].map(|i| (value + bg[i]).abs_diff(target[i]));
            let error = (surface, edge + stroke, edge);
            (value <= u16::from(a)).then_some((error, a.abs_diff(alpha), a, value as u8))
        })
        .min();
    match best {
        Some((_, _, a, v)) => Color32::from_rgba_premultiplied(v, v, v, a),
        None => ink.gamma_multiply_u8(alpha),
    }
}

// A8 strikes use four row-major quadrants in top-left, top-right,
// bottom-left, bottom-right order, with the outer pixel first. Keeping
// the sampling directions separate preserves the fractional edge at
// each tangent. The sheet mask also includes the soft edge of its rim.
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
    let rim = fill.blend(Color32::from_white_alpha(26));
    let mut image = ColorImage::filled([side, side], Color32::TRANSPARENT);
    for (i, &alpha) in masks[start..start + side * side].iter().enumerate() {
        let (x, y) = (i % side, i / side);
        let ink = if outlined && (x == 0 || y == 0) {
            rim
        } else if edge == Edge::Title {
            title_gloss(fill, side, x, y)
        } else if matches!(edge, Edge::Grip(_)) {
            grip_dot(fill, x * 12 / side, y * 12 / side)
        } else {
            fill
        };
        image.pixels[i] = match edge {
            Edge::Dimmed(tones) | Edge::Grip(Some(tones)) => dimmed_pixel(ink, alpha, tones),
            _ => shadow.blend(ink.gamma_multiply_u8(alpha)),
        };
    }
    image
}

fn title_gloss(fill: Color32, side: usize, x: usize, y: usize) -> Color32 {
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

fn title_fill(small: bool) -> Color32 {
    if small {
        Color32::from_rgb(240, 241, 239)
    } else {
        Color32::from_rgb(240, 240, 238)
    }
}

const TITLE_TINT: Color32 = Color32::from_rgb(239, 241, 239);

// The compositor draws the title in translucent black on a half-float
// surface. Quantize in that space before storing the final 8-bit color.
#[cfg(target_os = "macos")]
pub(super) fn title_image(label: &str, scale: usize, dark: bool) -> Option<ColorImage> {
    use half::f16;
    let mut image = crate::ui::core_text::window_title(label, scale)?;
    let fill = title_fill(scale == 1);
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
    let fill = title_fill(small);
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
    if small && rect.width() > 144. {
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
            Color32::from_rgb(248, 248, 247),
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
    let lower_right = match (ui.visuals().dark_mode, style, edge) {
        (false, Style::Window, _) => Edge::Grip(None),
        (false, Style::Preferences, Edge::Dimmed(tones)) => Edge::Grip(Some(tones)),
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
    let mut tile = ColorImage::filled([32, 32], Color32::from_white_alpha(26));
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
    let uv = |p: egui::Pos2| ((p - rect.min) / 16.).to_pos2();
    for r in [
        h.with_max_y(h.top() + 0.5),
        h.with_min_y(h.bottom() - 0.5),
        v.with_max_x(v.left() + 0.5),
        v.with_min_x(v.right() - 0.5),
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
        assert_eq!(cap[(15, 1)], Color32::from_rgb(247, 247, 246));
        assert_eq!(cap[(6, 6)], Color32::from_rgb(245, 245, 243));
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
        assert_eq!(retina[(14, 0)].a(), 12);
        assert_eq!(retina[(0, 14)].a(), 11);
        assert_eq!(retina[(7, 4)].a(), 132);
        assert_eq!(retina[(17, 0)].a(), 156);
        assert_eq!(retina[(0, 17)].a(), 148);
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

    #[cfg(target_os = "macos")]
    #[test]
    fn preference_curve_keeps_the_disabled_connector_edge() {
        // Native samples where the toolbar icon crosses the upper left corner.
        for (dark, side, point, stroke, expected) in [
            (true, 12, (8, 0), 115, 58),
            (true, 12, (9, 0), 63, 39),
            (false, 24, (1, 11), 93, 142),
        ] {
            let p = Palette::new(dark);
            let scale = side as f32 / 12.;
            let [wash, veil] = backdrop(scale);
            let edge = Edge::Dimmed(dimmed_tones(p, scale));
            let cap = corner(side, p.raised, edge, false, false);
            let base = Color32::from_gray(stroke).blend(wash).blend(veil);
            assert_eq!(base.blend(cap[point]).r(), expected, "stroke {stroke}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn light_sheet_preserves_toolbar_ink_at_standard_density() {
        let tones = dimmed_tones(Palette::new(false), 1.);
        for (a, tone, expected) in [(68, 140, 166), (192, 156, 216)] {
            let pixel = dimmed_pixel(Color32::from_gray(236), a, tones);
            assert_eq!(Color32::from_gray(tone).blend(pixel).r(), expected);
        }
    }

    #[test]
    fn plain_sheet_rounds_after_compositing_over_the_dimmed_panel() {
        let base = Color32::from_gray(113);
        let cap = corner(
            12,
            Color32::from_gray(51),
            Edge::Dimmed(dimmed_tones(Palette::new(true), 1.)),
            false,
            false,
        );
        assert_eq!(base.blend(cap[(9, 0)]).r(), 58);
        assert_eq!(base.blend(cap[(10, 0)]).r(), 55);
    }

    #[test]
    fn preference_corners_mix_once_over_both_canvas_and_address_field() {
        for (side, canvas, field) in [(12, 113, 123), (24, 114, 122)] {
            let tones = dimmed_tones(Palette::new(true), side as f32 / 12.);
            assert_eq!(tones, [canvas, field, 127, 177]);
            for (right, bottom) in [(false, false), (true, false), (true, true), (false, true)] {
                let mask = corner(side, Color32::WHITE, Edge::Plain, right, bottom);
                let cap = corner(
                    side,
                    Color32::from_gray(28),
                    Edge::Dimmed(tones),
                    right,
                    bottom,
                );
                for (coverage, pixel) in mask.pixels.iter().zip(&cap.pixels) {
                    let a = u16::from(coverage.a());
                    for tone in [canvas, field] {
                        let expected = if cfg!(target_os = "macos") && a == 141 && tone == 123 {
                            71 // Half-float rounding at the 1× address field.
                        } else {
                            (28 * a + u16::from(tone) * (255 - a) + 127) / 255
                        };
                        assert_eq!(
                            Color32::from_gray(tone).blend(*pixel).r(),
                            expected as u8,
                            "side {side}, background {tone}, coverage {a}"
                        );
                    }
                }
                for row in cap.pixels.chunks(side) {
                    assert!(row.windows(2).all(|v| v[0].a() <= v[1].a()));
                }
            }
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn light_corners_retain_compositor_rounding_on_both_window_surfaces() {
        for (panel, alpha, canvas_value, panel_value) in [
            (196, 68, 212, 207),
            (196, 214, 231, 229),
            (197, 12, 205, 199),
            (197, 156, 223, 221),
            (197, 206, 230, 228),
            (197, 252, 236, 235),
        ] {
            let scale = if panel == 196 { 1. } else { 2. };
            let tones = dimmed_tones(Palette::new(false), scale);
            let pixel = dimmed_pixel(Color32::from_gray(236), alpha, tones);
            for (tone, expected) in [(204, canvas_value), (panel, panel_value)] {
                assert_eq!(
                    Color32::from_gray(tone).blend(pixel).r(),
                    expected,
                    "coverage {alpha} over {tone}"
                );
            }
        }
    }

    #[test]
    fn resize_grip_is_embossed_inside_the_curve() {
        for scale in [1, 2] {
            let corner = corner(
                12 * scale,
                Color32::from_gray(236),
                Edge::Grip(None),
                true,
                true,
            );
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
}
