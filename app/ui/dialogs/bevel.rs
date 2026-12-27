//! Three rounded layers form the buttons. Cache an endcap pair and a
//! stretchable center strip per device scale, independent of label or width.
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, Ui, pos2};

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum Style {
    Normal,
    Hover,
    Disabled,
    Default,
    Preference,
}

impl Style {
    fn layers(self, y: f32, dark: bool) -> [Color32; 3] {
        let t = ((y - 2.) / 20.).clamp(0., 1.);
        if !dark {
            let primary = matches!(self, Self::Default | Self::Preference);
            let edge = match self {
                Self::Normal | Self::Hover => Color32::from_gray(169),
                Self::Disabled => Color32::from_gray(23),
                _ => Color32::from_rgb(90, 158, 230),
            };
            let blend = |a: f32, b: f32| (a + (b - a) * t).round() as u8;
            let (rim, face) = if primary {
                (
                    if y < 1.5 {
                        Color32::from_gray(253)
                    } else if y < 12. {
                        Color32::from_rgb(252, 252, 253)
                    } else {
                        Color32::from_rgb(228, 232, if y < 22.5 { 237 } else { 236 })
                    },
                    Color32::from_rgb(
                        blend(251.57, 224.29),
                        blend(252.073, 229.213),
                        blend(252.724, 234.944),
                    ),
                )
            } else {
                (
                    Color32::from_gray(if y < 12. { 253 } else { 236 }),
                    Color32::from_gray(blend(252.602, 233.932)),
                )
            };
            return [edge, rim, face];
        }
        if self == Self::Hover {
            let face = (42.4 - 6.6 * t).round() as u8;
            return [20, if y < 12. { 68 } else { 62 }, face].map(Color32::from_gray);
        }
        if matches!(self, Self::Normal | Self::Disabled) {
            let level = (41. - (y - 1.78) / 3.095).round().clamp(35., 41.) as u8;
            let rim = (66. - (y - 1.78) / 3.5).round().clamp(60., 66.) as u8;
            let stroke = if self == Self::Disabled { 23 } else { 20 };
            return [stroke, rim, level].map(Color32::from_gray);
        }
        // The sheet and the window use slightly different accent colors.
        let (stroke, shift) = match self {
            Self::Preference => (Color32::from_rgb(90, 158, 230), 1.),
            _ => (Color32::from_rgb(62, 160, 236), 0.),
        };
        let v = |from: f32, to: f32| (from + (to - from) * t).round() as u8;
        let fill = Color32::from_rgb(
            v(51.61 + shift, 43.33 + shift),
            v(58.44, 49.33),
            v(66.39 - shift, 56.35 - shift),
        );
        let rim = Color32::from_rgb(
            v(76. + shift, 68. + shift),
            v(82., 73.),
            v(89. - shift, 80. - shift),
        );
        [stroke, rim, fill]
    }
}

fn surface(style: Style, height: usize, dark: bool) -> ColorImage {
    let scale = height as f32 / 24.;
    let width = height / 2;
    let mut pixels = Vec::with_capacity(width * height);
    for row in 0..height {
        let layers = style.layers((row as f32 + 0.5) / scale, dark);
        let y = (row.min(height - 1 - row) as f32 + 0.5) / scale;
        for col in 0..width {
            let x = (col.min(width - 1 - col) as f32 + 0.5) / scale;
            let mut ink = Color32::TRANSPARENT;
            for (i, (layer, radius)) in layers.into_iter().zip([2.625, 2.25, 1.4375]).enumerate() {
                let center = i as f32 + radius;
                let dx = (center - x).max(0.);
                let dy = (center - y).max(0.);
                let coverage = ((radius - dx.hypot(dy)) * scale + 0.5).clamp(0., 1.);
                ink = ink.lerp_to_gamma(layer, coverage);
            }
            pixels.push(ink);
        }
    }
    ColorImage::new([width, height], pixels)
}

pub(super) fn draw(ui: &Ui, rect: Rect, style: Style, dark: bool) {
    let h = (rect.height() * ui.ctx().pixels_per_point())
        .round()
        .clamp(12., 128.) as usize;
    let key = egui::Id::new(("button-bevel", style, h, dark));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let handle = ui.ctx().load_texture(
                "button bevel",
                surface(style, h, dark),
                egui::TextureOptions::NEAREST,
            );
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
