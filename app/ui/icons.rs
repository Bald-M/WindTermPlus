//! Small vector icons with fractional strokes. Rasterizing once per scale
//! avoids snapping the two edges of a thin outline to the same device pixel.
use ab_glyph_rasterizer::{Rasterizer, point};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, pos2, vec2};

mod arrows;
mod choice;
mod devicon;
mod engines;
pub(super) use arrows::{disclosure, order_arrow, recent_arrow, sort_arrow, spin_arrow, triangle};
pub(super) use choice::{radio, switch};
mod presets;
pub(super) mod session;
pub(super) use engines::Engine;
mod toolbar;
pub(super) use toolbar::{Symbol, draw, grip, table_sign};

#[derive(Clone, Copy, Hash)]
pub(super) enum WindowControl {
    Close,
    Minimize,
    Zoom,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ControlState {
    Normal,
    Hover,
    Pressed,
    Inactive,
}

impl WindowControl {
    fn image(self, side: usize, state: ControlState, dark: bool) -> egui::ColorImage {
        // The native material dithers the three inactive controls separately.
        // Standard density also tints the light theme's normal and idle rings.
        const SMALL: usize = 16 * 12 * 12 * 4;
        const LARGE: usize = 10 * 24 * 24 * 4;
        const DATA: &[u8; SMALL + LARGE] = include_bytes!("../../assets/icons/window.rgba");
        let base = if side == 12 { 0 } else { SMALL };
        let index = match (self, state) {
            (_, ControlState::Inactive) if side == 12 && !dark => 13 + self as usize,
            (_, ControlState::Inactive) => 7 + self as usize,
            (_, ControlState::Normal) | (Self::Minimize, _) if side == 12 && !dark => {
                10 + self as usize
            }
            (Self::Close, ControlState::Hover) => 3,
            (Self::Zoom, ControlState::Hover) => 4,
            (Self::Close, ControlState::Pressed) => 5,
            (Self::Zoom, ControlState::Pressed) => 6,
            _ => self as usize,
        };
        let len = side * side * 4;
        let offset = base + index * len;
        egui::ColorImage::from_rgba_premultiplied([side; 2], &DATA[offset..offset + len])
    }

    pub(super) fn paint(self, ui: &Ui, center: Pos2, hover: bool, pressed: bool) {
        let state = match (pressed, hover) {
            (true, _) => ControlState::Pressed,
            (_, true) => ControlState::Hover,
            _ if ui.input(|i| i.focused) => ControlState::Normal,
            _ => ControlState::Inactive,
        };
        let scale = ui.ctx().pixels_per_point();
        let side = if scale <= 1. { 12 } else { 24 };
        let dark = ui.visuals().dark_mode;
        let id = egui::Id::new(("window-control", self, side, state, dark));
        let rect = Rect::from_center_size(center, vec2(12., 12.));
        bitmap(ui, rect, id, || self.image(side, state, dark));
    }
}

#[test]
fn window_symbols_have_transparent_corners_and_a_fine_outline() {
    for side in [12, 24] {
        for button in [
            WindowControl::Close,
            WindowControl::Minimize,
            WindowControl::Zoom,
        ] {
            let icon = button.image(side, ControlState::Normal, true);
            assert_eq!(icon[(0, 0)], Color32::TRANSPARENT);
            let center = (side / 2, side / 2);
            let middle = icon[center];
            assert_eq!(middle.a(), 255);
            assert!(icon[(side / 2, 0)].g() < middle.g());
            assert!(icon.pixels.iter().any(|p| (1..255).contains(&p.a())));
            let hot = button.image(side, ControlState::Hover, true);
            assert_eq!(hot[(side / 2, 0)], icon[(side / 2, 0)]);
            assert_eq!(
                hot[center] == middle,
                matches!(button, WindowControl::Minimize)
            );
            let down = button.image(side, ControlState::Pressed, true);
            assert!(
                matches!(button, WindowControl::Minimize) || down[center].g() < hot[center].g()
            );
            let idle = button.image(side, ControlState::Inactive, true);
            assert!(idle[center].r().abs_diff(idle[center].b()) <= 2);
            assert_eq!(idle[(0, 0)], Color32::TRANSPARENT);
        }
    }
}

pub(super) fn badge(ui: &Ui, at: Pos2, ink: Color32) {
    let scale = ui.ctx().pixels_per_point();
    if !matches!(scale, 1. | 2.) {
        ui.painter()
            .rect_filled(Rect::from_center_size(at, vec2(5., 5.)), 0., ink);
        return;
    }
    // A five-point square covers part of one extra row and column.
    // At 1x they precede the solid square, at 2x they follow it.
    let side = (5. * scale) as usize + 1;
    let size = egui::Vec2::splat(side as f32 / scale);
    let origin = at - egui::Vec2::splat(if scale == 1. { 3.5 } else { 3. });
    let id = egui::Id::new(("badge", side, ink));
    bitmap(ui, Rect::from_min_size(origin, size), id, || {
        badge_image(side, ink)
    });
}

fn badge_image(side: usize, ink: Color32) -> egui::ColorImage {
    let edge = if side == 6 { 0 } else { side - 1 };
    let mut image = egui::ColorImage::filled([side, side], ink);
    let fringe = |coverage: f32| {
        let [r, g, b, a] = ink.to_array().map(|v| (f32::from(v) * coverage) as u8);
        Color32::from_rgba_premultiplied(r, g, b, a)
    };
    // Keep the measured coverage until after premultiplication. Rounding
    // alpha to 222/255 first drops a level from the purple and pink edges.
    let fraction = 0.8708;
    let partial = fringe(fraction);
    for n in 0..side {
        image[(n, edge)] = partial;
        image[(edge, n)] = partial;
    }
    image[(edge, edge)] = fringe(fraction * fraction);
    image
}

pub(super) fn history_dot(ui: &Ui, at: Pos2) {
    const SMALL: usize = 6 * 6 * 4;
    const DATA: &[u8; SMALL + 12 * 12 * 4] = include_bytes!("../../assets/icons/history.rgba");
    let (size, samples) = match ui.ctx().pixels_per_point() {
        1. => (6, &DATA[..SMALL]),
        2. => (12, &DATA[SMALL..]),
        _ => {
            ui.painter()
                .circle_filled(at, 2.5, Color32::from_rgb(100, 149, 237));
            return;
        }
    };
    let id = egui::Id::new(("history-dot", size));
    bitmap(ui, Rect::from_center_size(at, vec2(6., 6.)), id, || {
        egui::ColorImage::from_rgba_premultiplied([size; 2], samples)
    });
}

/// Cover the leading point of the tab accent with a 1:2 slope. Each
/// crossed pixel column has a three-quarter and a quarter-covered row.
pub(super) fn tab_tip(ui: &Ui, at: Pos2, ink: Color32) {
    let width = ui.ctx().pixels_per_point().round().clamp(1., 5.) as usize;
    let id = egui::Id::new(("tab-tip", width, ink));
    bitmap(ui, Rect::from_min_size(at, vec2(1., 2.)), id, || {
        let mut image = egui::ColorImage::filled([width, 2 * width], Color32::TRANSPARENT);
        for x in 0..width {
            for y in 0..2 * x {
                image[(x, y)] = ink;
            }
            image[(x, 2 * x)] = ink.gamma_multiply_u8(192);
            image[(x, 2 * x + 1)] = ink.gamma_multiply_u8(64);
        }
        image
    });
}

fn checkbox_mask(side: usize, checked: bool, light: bool) -> egui::ColorImage {
    if let Some(image) = fitted_checkbox(side, checked, light) {
        return image;
    }
    let mut path = Rasterizer::new(side, side);
    let scale = side as f32 / 24.;
    let mut polygon = |vertices: &[(f32, f32)]| {
        let mut prev = vertices[vertices.len() - 1];
        for &(x, y) in vertices {
            path.draw_line(
                point(prev.0 * scale, prev.1 * scale),
                point(x * scale, y * scale),
            );
            prev = (x, y);
        }
    };
    // The icon has a leading inset, with a 3/4-point hollow border.
    let (l, t, r, b) = (7.265625, 4.8125, 21.761719, 19.304688);
    polygon(&[(l, t), (r, t), (r, b), (l, b)]);
    let inset = 0.7421875;
    let (left, right) = (8.011719, 21.023438);
    polygon(&[
        (left, t + inset),
        (left, b - inset),
        (right, b - inset),
        (right, t + inset),
    ]);
    if checked {
        polygon(&[
            (8.65, 11.81),
            (13.38, 16.54),
            (20.28, 9.34),
            (19., 8.11),
            (13.35, 14.),
            (9.9, 10.55),
        ]);
    }
    mask(path, side)
}

// The small checkbox strikes store the frame and tick as independent
// coverage channels. The 1x pen is narrower than one device pixel, so
// downsampling the 2x outline would make the inner edge too dark.
fn fitted_checkbox(side: usize, checked: bool, light: bool) -> Option<egui::ColorImage> {
    const SMALL: usize = 16 * 16 * 2;
    const GLYPHS: &[u8; 2 * SMALL + 32 * 32 * 2] = include_bytes!("../../assets/icons/checkbox.a8");
    let samples = match side {
        24 if light => &GLYPHS[SMALL..2 * SMALL],
        24 => &GLYPHS[..SMALL],
        48 => &GLYPHS[2 * SMALL..],
        _ => return None,
    };
    let scale = side / 24;
    let width = 16 * scale;
    let mut image = egui::ColorImage::filled([side, side], Color32::TRANSPARENT);
    for (index, &[frame, tick]) in samples.as_chunks::<2>().0.iter().enumerate() {
        let x = 7 * scale + index % width;
        let y = 4 * scale + index / width;
        let mark = Color32::from_white_alpha(if checked { tick } else { 0 });
        image[(x, y)] = Color32::from_white_alpha(frame).blend(mark);
    }
    Some(image)
}

fn mask(path: Rasterizer, side: usize) -> egui::ColorImage {
    let mut bitmap = egui::ColorImage::filled([side, side], Color32::TRANSPARENT);
    path.for_each_pixel(|i, coverage| {
        let a = (coverage * 255.).round() as u8;
        bitmap.pixels[i] = Color32::from_rgba_premultiplied(a, a, a, a);
    });
    bitmap
}

pub fn checkbox(ui: &Ui, at: Pos2, checked: bool, ink: Color32, light: bool) {
    let side = (24. * ui.ctx().pixels_per_point()).round().clamp(12., 120.) as usize;
    if light {
        // Fill to the centerline of the border, including its fractional
        // last column. The ink remains a separate layer on hover.
        let scale = side as f32 / 24.;
        let id = egui::Id::new(("checkbox-fill", side));
        bitmap(ui, Rect::from_min_size(at, vec2(24., 24.)), id, || {
            let mut path = Rasterizer::new(side, side);
            let [l, t, r, b] = [7.636, 5.182, 21.39, 18.936].map(|n| n * scale);
            let corners = [
                point(l, t),
                point(r, t),
                point(r, b),
                point(l, b),
                point(l, t),
            ];
            for line in corners.windows(2) {
                path.draw_line(line[0], line[1]);
            }
            mask(path, side)
        });
    }
    let id = egui::Id::new(("checkbox-mask", side, checked, light));
    show(ui, at, id, ink, || checkbox_mask(side, checked, light));
}

// The PNG samples are already premultiplied. A round trip through straight
// alpha would lose a level on some edges over the dark panels.
fn sheet(bytes: &[u8], size: [usize; 2]) -> Option<egui::ColorImage> {
    let image = eframe::icon_data::from_png_bytes(bytes).ok()?;
    (size == [image.width as usize, image.height as usize])
        .then(|| egui::ColorImage::from_rgba_premultiplied(size, &image.rgba))
}

fn show(ui: &Ui, at: Pos2, id: egui::Id, ink: Color32, image: impl FnOnce() -> egui::ColorImage) {
    bitmap(
        ui,
        Rect::from_min_size(at, vec2(24., 24.)),
        id.with(ink),
        || tint(image(), ink),
    );
}

fn tint(mut mask: egui::ColorImage, ink: Color32) -> egui::ColorImage {
    for pixel in &mut mask.pixels {
        *pixel = ink.gamma_multiply_u8(pixel.a());
    }
    mask
}

fn bitmap(ui: &Ui, rect: Rect, id: egui::Id, image: impl FnOnce() -> egui::ColorImage) {
    // A native strike is already antialiased. At other scales, interpolate
    // its coverage instead of repeating or dropping individual pixels.
    let filter = if matches!(ui.ctx().pixels_per_point(), 1. | 2.) {
        egui::TextureOptions::NEAREST
    } else {
        egui::TextureOptions::LINEAR
    };
    let id = id.with(filter);
    let cached = ui.data(|d| d.get_temp::<egui::TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let texture = ui.ctx().load_texture("symbol", image(), filter);
        ui.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    ui.painter().image(
        texture.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

/// The yellow warning sign of a message box, 44 by 40 points.
pub(super) fn caution(ui: &Ui, at: Pos2) {
    let scale = ui.ctx().pixels_per_point();
    let size = vec2(44., 40.);
    let [width, height] = [size.x, size.y].map(|n| (n * scale).round() as usize);
    let id = egui::Id::new(("caution", width));
    bitmap(ui, Rect::from_min_size(at, size), id, || {
        // Distance to a segment, and to the triangle joining three of them.
        let segment = |p: Pos2, a: Pos2, b: Pos2| {
            let t = ((p - a).dot(b - a) / (b - a).length_sq()).clamp(0., 1.);
            p.distance(a + (b - a) * t)
        };
        let corners = [pos2(22., 4.5), pos2(39.5, 35.5), pos2(4.5, 35.5)];
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
        let mut image = egui::ColorImage::filled([width, height], Color32::TRANSPARENT);
        for y in 0..height {
            for x in 0..width {
                let p = pos2(x as f32 + 0.5, y as f32 + 0.5) / scale;
                let mut edge = f32::INFINITY;
                let mut inside = true;
                for i in 0..3 {
                    let (a, b) = (corners[i], corners[(i + 1) % 3]);
                    edge = edge.min(segment(p, a, b));
                    inside &= (b - a).rot90().dot(p - a) <= 0.;
                }
                let edge = if inside { -edge } else { edge };
                let cover = |distance: f32| (0.5 - distance * scale).clamp(0., 1.);
                let t = p.y / size.y;
                let white = mix([252., 252., 252.], [232., 232., 232.], t);
                let yellow = if t < 0.25 {
                    mix([255., 232., 48.], [250., 220., 0.], t * 4.)
                } else {
                    mix([250., 220., 0.], [226., 164., 0.], (t - 0.25) / 0.65)
                };
                let bar = segment(p, pos2(22., 12.7), pos2(22., 23.3)) - 1.8;
                let dot = p.distance(pos2(22., 30.1)) - 2.1;
                let color = mix(white, yellow, cover(edge - 2.5));
                let color = mix(color, white, cover(bar.min(dot)));
                let [r, g, b] = color.map(|v| v.clamp(0., 255.).round() as u8);
                image[(x, y)] = Color32::from_rgb(r, g, b).gamma_multiply(cover(edge - 4.5));
            }
        }
        image
    });
}

#[derive(Clone, Copy, Hash)]
pub(super) enum ColorSymbol<'a> {
    Emoji(char),
    Folder,
    File(&'a str, bool),
}

// Extensions come from directory entries and have no fixed vocabulary.
// Bound the number of file textures and negative lookups per context.
#[cfg(target_os = "macos")]
fn cache_file_icon(
    data: &mut egui::util::IdTypeMap,
    id: egui::Id,
    texture: Option<egui::TextureHandle>,
) {
    use std::collections::VecDeque;
    let keys = data.get_temp_mut_or_default::<VecDeque<egui::Id>>(egui::Id::new("file-icon-keys"));
    keys.push_back(id);
    if keys.len() > 256
        && let Some(old) = keys.pop_front()
    {
        data.remove::<Option<egui::TextureHandle>>(old);
    }
    data.insert_temp(id, texture);
}

#[cfg(target_os = "macos")]
fn adjust_file_coverage(image: &mut egui::ColorImage, background: Color32) {
    // Qt and the GPU round the uncovered part of a gray row differently
    // at very low alpha. Preserve AppKit's premultiplied foreground.
    for pixel in &mut image.pixels {
        if super::theme::blend_excess(background, pixel.a()) != 0 {
            *pixel =
                Color32::from_rgba_premultiplied(pixel.r(), pixel.g(), pixel.b(), pixel.a() + 1);
        }
    }
}

pub fn color_symbol(ui: &Ui, center: Pos2, symbol: ColorSymbol<'_>, fallback: &str, tint: Color32) {
    color_symbol_on(ui, center, symbol, fallback, tint, None);
}

pub(super) fn color_symbol_on(
    ui: &Ui,
    center: Pos2,
    symbol: ColorSymbol<'_>,
    fallback: &str,
    tint: Color32,
    selection: Option<Color32>,
) {
    #[cfg(target_os = "macos")]
    {
        let scale = ui.ctx().pixels_per_point().round().clamp(1., 4.) as usize;
        let id = egui::Id::new(("color-symbol", symbol, scale, selection));
        let texture = ui
            .data(|d| d.get_temp::<Option<egui::TextureHandle>>(id))
            .unwrap_or_else(|| {
                let texture = match symbol {
                    ColorSymbol::Emoji(ch) => super::core_text::emoji(ch, scale),
                    ColorSymbol::Folder => super::core_text::file_symbol(None, scale),
                    ColorSymbol::File(ext, executable) => {
                        super::core_text::file_symbol(Some((ext, executable)), scale)
                    }
                }
                .map(|mut image| {
                    if let Some(background) = selection {
                        adjust_file_coverage(&mut image, background);
                    }
                    ui.ctx()
                        .load_texture("color symbol", image, egui::TextureOptions::LINEAR)
                });
                ui.data_mut(|d| {
                    if matches!(symbol, ColorSymbol::File(..)) {
                        cache_file_icon(d, id, texture.clone());
                    } else {
                        d.insert_temp(id, texture.clone());
                    }
                });
                texture
            });
        if let Some(texture) = texture {
            let side = texture.size()[0] as f32 / scale as f32;
            ui.painter().image(
                texture.id(),
                Rect::from_center_size(center, vec2(side, side)),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            return;
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (symbol, selection);
    super::widgets::text(ui, center, egui::Align2::CENTER_CENTER, fallback, 14., tint);
}

/// Draws a double-width symbol from the system's color font over its cells.
#[cfg(target_os = "macos")]
pub(super) fn terminal_emoji(paint: &egui::Painter, cell: Rect, ch: char, size: f32) -> bool {
    if !matches!(ch as u32, 0x2300..=0x2bff | 0x1f000..=0x1faff) {
        return false;
    }
    let ctx = paint.ctx();
    let scale = ctx.pixels_per_point().round().clamp(1., 4.) as usize;
    let id = egui::Id::new(("terminal-emoji", ch, scale));
    let texture = ctx
        .data(|d| d.get_temp::<Option<egui::TextureHandle>>(id))
        .unwrap_or_else(|| {
            let texture = super::core_text::emoji(ch, scale)
                .map(|image| ctx.load_texture("emoji", image, egui::TextureOptions::LINEAR));
            ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
            texture
        });
    let Some(texture) = texture else {
        return false;
    };
    // The bitmap holds a 12-point glyph, 4 points in and 7 above its bottom edge.
    let zoom = size / 12.;
    let baseline = cell.center().y + 6. * size / 13.;
    let min = pos2(cell.left() + 1. - 4. * zoom, baseline - 17. * zoom);
    paint.image(
        texture.id(),
        Rect::from_min_size(min, egui::Vec2::splat(24. * zoom)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    true
}

#[cfg(not(target_os = "macos"))]
pub(super) fn terminal_emoji(_: &egui::Painter, _: Rect, _: char, _: f32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn file_shadow_keeps_its_coverage_on_an_inactive_selection() {
        let paper = super::super::theme::Palette::new(false);
        let ink = Color32::from_black_alpha(4);
        let mut image = egui::ColorImage::filled([1, 1], ink);
        adjust_file_coverage(&mut image, paper.selected);
        assert_eq!(paper.selected.blend(image[(0, 0)]).r(), 219);
        for bg in [paper.canvas, paper.focused_selection()] {
            let mut image = egui::ColorImage::filled([1, 1], ink);
            adjust_file_coverage(&mut image, bg);
            assert_eq!(image[(0, 0)], ink);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn file_icon_cache_releases_old_entries_including_misses() {
        let mut data = egui::util::IdTypeMap::default();
        for i in 0..512 {
            cache_file_icon(&mut data, egui::Id::new(i), None);
        }
        let known = |i: i32| {
            data.get_temp::<Option<egui::TextureHandle>>(egui::Id::new(i))
                .is_some()
        };
        assert!(!known(0));
        assert!(known(511));
    }

    #[test]
    fn dock_badges_preserve_partial_channels_on_both_edges() {
        for (side, edge) in [(6, 0), (11, 10)] {
            for (rgb, line, corner) in [
                (0xf08080, [208, 111, 111, 222], [181, 97, 97, 193]),
                (0x5461a1, [73, 84, 140, 222], [63, 73, 122, 193]),
                (0x1e90ff, [26, 125, 222, 222], [22, 109, 193, 193]),
                (0xa0d9f6, [139, 188, 214, 222], [121, 164, 186, 193]),
                (0x9370db, [128, 97, 190, 222], [111, 84, 166, 193]),
                (0xff1493, [222, 17, 128, 222], [193, 15, 111, 193]),
            ] {
                let ink = crate::ui::theme::hex(rgb);
                let square = badge_image(side, ink);
                assert_eq!(square[(1, 1)], ink);
                assert_eq!(square[(1, edge)].to_array(), line);
                assert_eq!(square[(edge, 1)].to_array(), line);
                assert_eq!(square[(edge, edge)].to_array(), corner);
            }
        }
    }

    #[test]
    fn light_checkbox_preserves_fractional_coverage_inside_the_pen() {
        let mask = checkbox_mask(24, true, true);
        assert_eq!(mask[(8, 5)].a(), 137);
        assert_eq!(mask[(8, 12)].a(), 27);
        assert_eq!(mask[(8, 18)].a(), 120);
    }

    #[test]
    fn checkmark_preserves_the_thin_border_and_two_different_slopes() {
        let unchecked = checkbox_mask(48, false, false);
        let checked = checkbox_mask(48, true, false);
        assert_eq!(unchecked[(16, 15)].a(), 4);
        assert_eq!(unchecked[(14, 15)].a(), 120);
        assert_eq!(unchecked[(20, 9)].a(), 96);
        assert_eq!(unchecked[(25, 26)].a(), 0);
        assert_eq!(checked[(20, 26)].a(), 197);
        assert_eq!(checked[(33, 26)].a(), 38);
        assert_eq!(checkbox_mask(24, true, false)[(12, 13)].a(), 201);
        for side in [24, 36, 48, 72] {
            let mark = checkbox_mask(side, true, false);
            assert_eq!(mark[(0, 0)], Color32::TRANSPARENT);
            assert!(mark[(side / 2, side * 9 / 16)].a() > 128);
        }
    }
}
