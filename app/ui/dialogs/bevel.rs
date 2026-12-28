//! Three rounded layers form the buttons. Cache an endcap pair and a
//! stretchable center strip per device scale, independent of label or width.
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, Ui, pos2};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Style {
    Normal,
    Hover,
    Pressed,
    Disabled,
    Default,
    DefaultHover,
    Preference,
    PreferenceHover,
}

impl Style {
    pub(super) fn hovered(self) -> Self {
        match self {
            Self::Normal => Self::Hover,
            Self::Default => Self::DefaultHover,
            Self::Preference => Self::PreferenceHover,
            _ => self,
        }
    }

    fn converted(self) -> bool {
        matches!(self, Self::Default | Self::DefaultHover)
    }

    fn edge(self, dark: bool) -> Color32 {
        match self {
            Self::Default
            | Self::DefaultHover
            | Self::Preference
            | Self::PreferenceHover
            | Self::Pressed => Color32::from_rgb(90, 158, 230),
            Self::Disabled => Color32::from_gray(if dark { 23 } else { 201 }),
            _ => Color32::from_gray(if dark { 20 } else { 169 }),
        }
    }

    // Interpolate the face under the highlight too. Rounding an independent
    // gradient for the rim produces visible bands, especially in light mode.
    fn face(self, row: f32, dark: bool) -> Color32 {
        if self == Self::Pressed {
            return if dark {
                Color32::from_rgb(41, 45, 51)
            } else {
                Color32::from_rgb(207, 212, 217)
            };
        }
        let t = (row - 3.5) / 40.;
        let ramp = |start: f32, end: f32| (start + (end - start) * t).round() as u8;
        let primary = matches!(self, Self::Default | Self::Preference);
        let lifted = matches!(self, Self::DefaultHover | Self::PreferenceHover);
        match (dark, primary) {
            (true, _) if lifted => {
                Color32::from_rgb(ramp(54.72, 46.13), ramp(60.78, 51.27), ramp(68.07, 57.41))
            }
            (false, _) if lifted => Color32::from_rgb(
                ramp(252.296, 233.465),
                ramp(253.055, 238.068),
                ramp(253.885, 243.863),
            ),
            (true, true) => {
                Color32::from_rgb(ramp(52.61, 44.33), ramp(58.44, 49.33), ramp(65.39, 55.35))
            }
            (true, false) if self == Self::Hover => Color32::from_gray(ramp(42.5, 35.8)),
            (true, false) => Color32::from_gray(ramp(40.92, 34.46)),
            (false, true) => Color32::from_rgb(
                ramp(251.605, 224.237).max(224),
                ramp(252.106, 229.076).max(229),
                ramp(252.776, 234.845),
            ),
            (false, false) if self == Self::Hover => Color32::from_gray(ramp(253.6667, 243.)),
            (false, false) => Color32::from_gray(ramp(252.602, 233.932)),
        }
    }
}

// The saved-session accent is specified in Display P3. Convert after
// compositing the two strokes, since their coverage is in display space.
fn sheet_accent(color: Color32) -> Color32 {
    use egui::epaint::ecolor::{
        gamma_u8_from_linear_f32 as gamma, linear_f32_from_gamma_u8 as linear,
    };
    // Calibrated 8-bit swatches for the low-contrast part of the ramp
    // (including neutral ink blended over it). The continuous matrix
    // alone rounds these colors one level away from the native palette.
    let rgb = [color.r(), color.g(), color.b()];
    match rgb {
        [40, 53, 67] => return Color32::from_rgb(36, 54, 68),
        [47, 53, 59] => return Color32::from_rgb(45, 53, 60),
        [49, 55, 61] => return Color32::from_rgb(47, 55, 62),
        [58, 64, 69] => return Color32::from_rgb(56, 64, 70),
        [62, 67, 72] => return Color32::from_rgb(61, 67, 72),
        [70, 74, 79] => return Color32::from_rgb(69, 74, 79),
        [81, 86, 90] => return Color32::from_rgb(80, 86, 91),
        [87, 90, 95] => return Color32::from_rgb(86, 90, 95),
        _ => {}
    }
    let [r, g, b] = rgb.map(linear);
    Color32::from_rgb(
        gamma(1.224745 * r - 0.224904 * g),
        gamma(1.042081 * g - 0.042058 * r),
        gamma(1.098537 * b - 0.078655 * g - 0.019642 * r),
    )
}

// One octant of the two 1 pt strokes at 2x. Each stroke has a 2 pt
// centerline radius. The inner highlight is offset by 1 pt on both axes.
// These are coverage values, independent of the theme and button width.
fn stroke(x: usize, y: usize, right: bool, bottom: bool) -> u8 {
    // Rasterization includes the leading edge of a span and excludes the
    // trailing edge. Preserve that rounding on the opposite endcaps.
    let trailing = if x < y { right } else { bottom };
    match (x.min(y), x.max(y)) {
        (0, 0..=1) => 0,
        (0, 2) => 50 - u8::from(right && (x == 0 || bottom)),
        (0, 3) => 173,
        (0, 4) => 229 - u8::from(trailing),
        (1, 1) => 103 - u8::from(right || bottom),
        (1, 2) if x == 1 && right && bottom => 250,
        (1, 2) => 251,
        (0..=1, _) => 255,
        (2, 2) => 242,
        (2, 3) => 93,
        (2, 4) => 12,
        _ => 0,
    }
}

fn surface(style: Style, height: usize, dark: bool) -> ColorImage {
    debug_assert!(matches!(height, 24 | 48));
    let width = height / 2;
    let mut pixels = Vec::with_capacity(width * height);
    let edge = style.edge(dark);
    // Only the high-resolution saved sheet uses the Display P3 accent.
    let accent = dark && style.converted() && height == 48;
    // The native 1x control samples the even texels of the 2x bevel.
    for row in 0..height {
        let sample = row * 48 / height;
        let y = sample.min(47 - sample);
        let bottom = sample >= 24;
        let face = style.face(sample as f32, dark);
        for col in 0..width {
            let sample = col * 24 / width;
            let x = sample.min(23 - sample);
            let right = sample >= 12;
            let outline = edge.gamma_multiply_u8(stroke(x, y, right, bottom));
            // The brush ends on the centerline of the stroke. Its
            // coverage is still visible under a partially covered edge.
            let coverage = match (x.min(y), x.max(y)) {
                (1, 2) => 29,
                (0..=1, _) => 0,
                (2, 2) => 237,
                _ => 255,
            };
            let highlight = if x >= 2 && y >= 2 {
                stroke(x - 2, y - 2, right, bottom)
            } else {
                0
            };
            let ink = face
                .gamma_multiply_u8(coverage)
                .blend(outline)
                .blend(Color32::from_white_alpha(30).gamma_multiply_u8(highlight));
            pixels.push(if accent && ink.a() != 0 {
                sheet_accent(Color32::from_gray(28).blend(ink))
            } else {
                ink
            });
        }
    }
    ColorImage::new([width, height], pixels)
}

// The native strikes have a calibrated pixel phase. Between them let the
// GPU sample the high-resolution bevel at texel centers on both axes.
fn strike(height: usize) -> (usize, egui::TextureOptions) {
    match height {
        24 | 48 => (height, egui::TextureOptions::NEAREST),
        _ => (48, egui::TextureOptions::LINEAR),
    }
}

pub(super) fn draw(ui: &Ui, rect: Rect, style: Style, dark: bool) {
    let height = (rect.height() * ui.ctx().pixels_per_point()).round() as usize;
    let (h, filter) = strike(height);
    let key = egui::Id::new(("button-bevel", style, h, dark, filter));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let handle = ui
                .ctx()
                .load_texture("button bevel", surface(style, h, dark), filter);
            ui.data_mut(|d| d.insert_temp(key, handle.clone()));
            handle
        });
    let cap = 5_f32.min(rect.width() / 2.);
    let side = cap / 12.;
    let left = rect.left() + cap;
    let right = rect.right() - cap;
    for (a, b, u, v) in [
        (rect.left(), left, 0., side),
        (left, right, side, 1. - side),
        (right, rect.right(), 1. - side, 1.),
    ] {
        let dst = Rect::from_min_max(Pos2::new(a, rect.top()), pos2(b, rect.bottom()));
        ui.painter().image(
            texture.id(),
            dst,
            Rect::from_min_max(pos2(u, 0.), pos2(v, 1.)),
            Color32::WHITE,
        );
    }
}

// Blend the native glyphs with each gradient row before the last color
// conversion. Other scales and complex scripts use the ordinary text path.
#[cfg(target_os = "macos")]
pub(super) fn label(
    ui: &Ui,
    rect: Rect,
    label: &str,
    ink: Color32,
    style: Style,
    dark: bool,
) -> bool {
    use crate::ui::{core_text::NativeText, theme::attenuate};
    let scale = ui.ctx().pixels_per_point();
    let advance = crate::ui::theme::ui_width(label.trim_start_matches('&'));
    if (dark && (!style.converted() || scale != 2.))
        || !matches!(scale, 1. | 2.)
        || advance + 6. > rect.width()
        || rect.height() != 24.
        || !label.is_ascii()
    {
        return false;
    }
    // Match the center phase while sharing the texture across button widths.
    let natural = ((advance + 8.) * scale).ceil() as usize;
    let width = natural + ((natural ^ (rect.width() * scale).round() as usize) & 1);
    let points = width as f32 / scale;
    let height = (rect.height() * scale) as usize;
    let id = egui::Id::new(("sheet-label", label, ink, style, dark, height, width));
    let handle = ui.data(|d| d.get_temp::<egui::TextureHandle>(id));
    let handle = if let Some(handle) = handle {
        handle
    } else {
        let Some(mask) = ui
            .ctx()
            .with_plugin::<NativeText, _>(|font| font.button_mask(label, height, width))
            .flatten()
        else {
            return false;
        };
        let mut image = ColorImage::filled([width, height], Color32::TRANSPARENT);
        for (row, coverage) in mask.chunks_exact(width).enumerate() {
            let face = style.face((row * 48 / height) as f32, dark);
            for (col, &a) in coverage.iter().enumerate() {
                if a != 0 {
                    let mix = |fg, bg| attenuate(fg, a) + attenuate(bg, 255 - a);
                    let color = Color32::from_rgb(
                        mix(ink.r(), face.r()),
                        mix(ink.g(), face.g()),
                        mix(ink.b(), face.b()),
                    );
                    image[(col, row)] = if dark { sheet_accent(color) } else { color };
                }
            }
        }
        let handle = ui
            .ctx()
            .load_texture("sheet label", image, egui::TextureOptions::NEAREST);
        ui.data_mut(|d| d.insert_temp(id, handle.clone()));
        handle
    };
    ui.painter().image(
        handle.id(),
        Rect::from_center_size(rect.center(), egui::vec2(points, 24.)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_and_inner_highlight_follow_the_vertical_ramp() {
        let standard = surface(Style::Default, 24, true);
        assert_eq!(standard[(6, 0)].to_array(), [90, 158, 230, 255]);
        assert_eq!(standard[(6, 19)].to_array(), [45, 51, 57, 255]);
        assert_eq!(
            surface(Style::Disabled, 24, false)[(6, 0)],
            Color32::from_gray(201)
        );
        let save = surface(Style::Default, 48, true);
        let prefs = surface(Style::Preference, 48, true);
        assert_eq!(save[(12, 0)].to_array(), [62, 160, 236, 255]);
        assert_eq!(save[(12, 19)].to_array(), [47, 55, 62, 255]);
        assert_eq!(save[(12, 29)].to_array(), [45, 53, 60, 255]);
        assert_eq!(prefs[(12, 19)].to_array(), [49, 55, 61, 255]);
        assert_eq!(prefs[(3, 20)].to_array(), [73, 79, 84, 255]);
        let light = surface(Style::Normal, 48, false);
        assert_eq!(light[(3, 20)], Color32::from_gray(246));
        let hover = surface(Style::Hover, 48, true);
        assert_eq!(hover[(3, 20)], Color32::from_gray(65));
        assert_eq!(hover[(12, 20)], Color32::from_gray(40));
    }

    #[test]
    fn hovering_lifts_the_face_and_pressing_flattens_it_inside_the_highlight() {
        for height in [24, 48] {
            let x = height / 4;
            let y = height * 20 / 48;
            for (dark, hover, pressed) in [
                (true, 40, Color32::from_rgb(41, 45, 51)),
                (false, 249, Color32::from_rgb(207, 212, 217)),
            ] {
                let hot = surface(Style::Hover, height, dark);
                assert_eq!(hot[(x, y)], Color32::from_gray(hover));
                let down = surface(Style::Pressed, height, dark);
                assert_eq!(down[(x, 0)], Color32::from_rgb(90, 158, 230));
                assert!(down[(x, height / 24)].r() > pressed.r());
                for y in height / 12..height - height / 12 {
                    assert_eq!(down[(x, y)], pressed);
                }
            }
        }
    }

    #[test]
    fn hovering_a_default_button_keeps_the_accent_and_lifts_the_face() {
        for (height, dark, rows) in [
            (
                48,
                true,
                [(6, [54, 60, 67]), (21, [51, 57, 63]), (42, [46, 52, 58])],
            ),
            (
                24,
                false,
                [
                    (3, [251, 252, 253]),
                    (12, [243, 245, 249]),
                    (21, [234, 239, 244]),
                ],
            ),
        ] {
            assert!(Style::Preference.hovered() == Style::PreferenceHover);
            assert!(Style::Default.hovered() == Style::DefaultHover);
            let image = surface(Style::PreferenceHover, height, dark);
            let normal = surface(Style::Default, height, dark);
            let native = surface(Style::DefaultHover, height, dark);
            assert_eq!(image[(6, 0)], Color32::from_rgb(90, 158, 230));
            for (y, [r, g, b]) in rows {
                let sample = (y * 48 / height) as f32;
                let face = Style::PreferenceHover.face(sample, dark);
                assert_eq!(face, Color32::from_rgb(r, g, b), "row {y}");
                assert_eq!(image[(height / 4, y)], face);
                assert_ne!(native[(height / 4, y)], normal[(height / 4, y)]);
            }
        }
    }

    #[test]
    fn disabling_a_button_preserves_the_theme_at_both_resolutions() {
        for height in [24, 48] {
            for (dark, level) in [(true, 23), (false, 201)] {
                let image = surface(Style::Disabled, height, dark);
                assert_eq!(image[(height / 4, 0)], Color32::from_gray(level));
                assert_eq!(image[(0, height / 2)], Color32::from_gray(level));
            }
        }
    }

    #[test]
    fn bevel_strokes_have_distinct_antialiased_edges() {
        let paper = Color32::from_gray(236);
        for (style, intensity) in [(Style::Normal, 172), (Style::Hover, 173)] {
            let surface = surface(style, 48, false);
            for col in [2, 21] {
                assert_eq!(
                    paper.blend(surface[(col, 45)]),
                    Color32::from_gray(intensity)
                );
            }
        }
        let normal = surface(Style::Normal, 48, true);
        assert_eq!(normal[(0, 0)], Color32::TRANSPARENT);
        assert_eq!(normal[(5, 0)], Color32::from_gray(20));
        assert_eq!(normal[(3, 2)], Color32::from_gray(33));
        assert_eq!(normal[(3, 3)], Color32::from_gray(51));
        assert_eq!(normal[(4, 4)], Color32::from_gray(64));
        assert_eq!(normal[(6, 4)], Color32::from_gray(42));
    }

    #[test]
    fn fractional_bevels_retain_the_outline_on_all_four_sides() {
        for height in [18, 36] {
            let (strike, filter) = strike(height);
            assert_eq!(filter, egui::TextureOptions::LINEAR);
            let image = surface(Style::Normal, strike, true);
            let w = image.width();
            let h = image.height();
            // Both neighbors of each edge texel must be inside the stroke.
            let footprint = 0.5 * h as f32 / height as f32 - 0.5;
            for n in [footprint.floor() as usize, footprint.ceil() as usize] {
                for edge in [
                    (n, h / 2),
                    (w - n - 1, h / 2),
                    (w / 2, n),
                    (w / 2, h - n - 1),
                ] {
                    assert_eq!(image[edge], Color32::from_gray(20), "{height}px {edge:?}");
                }
            }
        }
    }
}
