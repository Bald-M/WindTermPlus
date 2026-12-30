//! Native window material. The four premultiplied corners include the short
//! penumbra nearest the contour. All pixels outside the curve transmit the
//! live workbench. The long edges use a repeating, one-device-pixel rim.
use super::{Color32, ColorImage, Rect, Ui, egui, pos2};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) struct Frame {
    pub scale: usize,
    pub dark: bool,
    pub active: bool,
}

impl Frame {
    pub fn from_ui(ui: &Ui) -> Self {
        Self {
            scale: if ui.ctx().pixels_per_point() <= 1. {
                1
            } else {
                2
            },
            dark: ui.visuals().dark_mode,
            active: ui.input(|i| i.focused),
        }
    }

    // Both densities store dark and light material, focused then inactive.
    fn index(self) -> usize {
        usize::from(!self.dark) * 2 + usize::from(!self.active)
    }

    pub fn title(self) -> Color32 {
        match (self.scale, self.dark, self.active) {
            (1, true, true) => Color32::from_rgb(241, 241, 240),
            (1, false, true) => Color32::from_rgb(241, 240, 239),
            (1, true, false) => Color32::from_rgb(232, 231, 230),
            (1, false, false) => Color32::from_rgb(231, 231, 230),
            (_, _, false) => Color32::from_rgb(231, 230, 230),
            _ => Color32::from_rgb(240, 240, 238),
        }
    }

    pub fn tint(self) -> Color32 {
        if !self.active || self.scale != 1 {
            self.title()
        } else if self.dark {
            Color32::from_rgb(241, 241, 239)
        } else {
            Color32::from_rgb(241, 239, 239)
        }
    }

    // Replace the near part of the nine-slice shadow in the same pass.
    // This avoids rounding the translucent rim against a second shadow.
    // The light strike has a resize grip in its lower right corner. Without
    // one, the lower left corner is mirrored there.
    pub fn corners(self, image: &mut ColorImage, inset: usize, grip: bool) {
        // The outside A8 strike is twice as wide as the RGBA curve.
        // Its inner square is clear so the straight sides remain live.
        const SMALL: usize = 4 * 4 * 12 * 12 * 4;
        const LARGE: usize = SMALL * 4;
        const MASK_1: &[u8; SMALL] = include_bytes!("../../../../assets/ui/frame-12.a8");
        const MASK_2: &[u8; LARGE] = include_bytes!("../../../../assets/ui/frame-24.a8");
        const INK_1: &[u8; SMALL] = include_bytes!("../../../../assets/ui/frame-12.rgba");
        const INK_2: &[u8; LARGE] = include_bytes!("../../../../assets/ui/frame-24.rgba");
        let (mask, ink): (&[u8], &[u8]) = if self.scale == 1 {
            (MASK_1, INK_1)
        } else {
            (MASK_2, INK_2)
        };
        let side = 12 * self.scale;
        let span = side * 2;
        let outer = inset - side / 2;
        let last = image.width() - 1;
        for i in 0..4 {
            let strike = if i == 3 && !grip { 2 } else { i };
            let start = (self.index() * 4 + strike) * span * span;
            let pos = |x, y| {
                (
                    if i % 2 == 0 { x } else { last - x },
                    if i < 2 { y } else { last - y },
                )
            };
            for j in 0..span * span {
                let (x, y) = (outer + j % span, outer + j / span);
                if x < inset || y < inset {
                    image[pos(x, y)] = Color32::from_black_alpha(mask[start + j]);
                }
            }
            for (j, p) in ink[start..start + span * span]
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
            {
                image[pos(inset + j % side, inset + j / side)] =
                    Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]);
            }
        }
    }

    // Dither has a 32-pixel period. The title's curved inset at 1x adds
    // non-repeating caps. Each side also has a short title-colored segment.
    fn edge(self, vertical: bool, length: usize) -> ColorImage {
        const PERIOD: usize = 32;
        const CAP: usize = 71;
        const SMALL: &[u8; 4 * (2 * CAP + 4 * PERIOD + 2 * 16) * 3] =
            include_bytes!("../../../../assets/ui/frame-12.rgb");
        const LARGE: &[u8; 4 * (4 * PERIOD + 2 * 32) * 3] =
            include_bytes!("../../../../assets/ui/frame-24.rgb");
        let bytes: &[u8] = if self.scale == 1 { SMALL } else { LARGE };
        let data = &bytes[bytes.len() / 4 * self.index()..];
        let sample = |i: usize| {
            let p = &data[3 * i..];
            Color32::from_rgb(p[0], p[1], p[2])
        };
        let cap = if self.scale == 1 { CAP } else { 0 };
        let radius = 12 * self.scale;
        let title = 16 * self.scale;
        let size = if vertical { [2, length] } else { [length, 2] };
        let mut img = ColorImage::filled(size, Color32::TRANSPARENT);
        for i in radius..length.saturating_sub(radius) {
            for side in [0, 1] {
                let edge = if vertical { 1 + side } else { 3 * side };
                let pattern = 2 * cap + edge * PERIOD + i % PERIOD;
                let px = if edge == 0 {
                    if i < radius + cap {
                        sample(i - radius)
                    } else if length - i <= radius + cap {
                        sample(2 * cap + radius - (length - i))
                    } else {
                        sample(pattern)
                    }
                } else if vertical && i < radius + title {
                    sample(2 * cap + 4 * PERIOD + side * title + i - radius)
                } else {
                    // Preserve live tab and session colors under the rim.
                    let alpha = if self.dark || (vertical && i < 52 * self.scale) {
                        super::RIM
                    } else {
                        // Foreground is white over the 236-gray footer.
                        let delta = u16::from(sample(pattern).r().saturating_sub(236));
                        ((delta * 255 + 9) / 19) as u8
                    };
                    Color32::from_white_alpha(alpha)
                };
                img[if vertical { (side, i) } else { (i, side) }] = px;
            }
        }
        img
    }

    pub fn rim(self, ui: &Ui, rect: Rect) {
        let line = 1. / ui.ctx().pixels_per_point();
        for vertical in [false, true] {
            let length = if vertical {
                rect.height()
            } else {
                rect.width()
            };
            let pixels = (length * self.scale as f32).round() as usize;
            let id = egui::Id::new(("window edge", self, vertical));
            let texture = ui
                .data(|d| d.get_temp::<egui::TextureHandle>(id))
                .filter(|h| h.size()[usize::from(vertical)] == pixels)
                .unwrap_or_else(|| {
                    let tex = ui.ctx().load_texture(
                        "window edge",
                        self.edge(vertical, pixels),
                        egui::TextureOptions::NEAREST,
                    );
                    ui.data_mut(|d| d.insert_temp(id, tex.clone()));
                    tex
                });
            let mut bounds = rect;
            for side in [0., 0.5] {
                let uv = if vertical {
                    let x = if side == 0. {
                        rect.left()
                    } else {
                        rect.right() - line
                    };
                    bounds.min.x = x;
                    bounds.max.x = x + line;
                    Rect::from_min_max(pos2(side, 0.), pos2(side + 0.5, 1.))
                } else {
                    let y = if side == 0. {
                        rect.top()
                    } else {
                        rect.bottom() - line
                    };
                    bounds.min.y = y;
                    bounds.max.y = y + line;
                    Rect::from_min_max(pos2(0., side), pos2(1., side + 0.5))
                };
                ui.painter().image(texture.id(), bounds, uv, Color32::WHITE);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_window_material_keeps_the_shadow_translucent_and_tangents_opaque() {
        for scale in [1, 2] {
            for dark in [false, true] {
                for active in [false, true] {
                    let frame = Frame {
                        scale,
                        dark,
                        active,
                    };
                    let mut image = ColorImage::filled([80 * scale; 2], Color32::TRANSPARENT);
                    frame.corners(&mut image, 20 * scale, true);
                    let mid = 31 * scale;
                    assert_eq!(image[(mid, mid)], frame.title());
                    assert_eq!(
                        image[(mid, 80 * scale - 1 - mid)],
                        Color32::from_gray(if dark { 28 } else { 236 })
                    );
                    let shade = image[(19 * scale, 19 * scale)];
                    assert_eq!(shade.r(), 0);
                    assert!((1..100).contains(&shade.a()));
                    assert!(
                        image
                            .pixels
                            .iter()
                            .all(|p| p.r().max(p.g()).max(p.b()) <= p.a())
                    );
                    let top = frame.edge(false, 640 * scale);
                    assert_eq!(top[(110, 0)], top[(142, 0)]);
                    assert_ne!(top[(110, 0)], frame.title());
                }
            }
        }
    }

    #[test]
    fn title_material_distinguishes_standard_density_tints() {
        let dark = Frame {
            scale: 1,
            dark: true,
            active: true,
        };
        let light = Frame {
            dark: false,
            ..dark
        };
        assert_eq!(dark.title(), Color32::from_rgb(241, 241, 240));
        assert_eq!(dark.tint(), Color32::from_rgb(241, 241, 239));
        assert_eq!(light.title(), Color32::from_rgb(241, 240, 239));
        assert_eq!(light.tint(), Color32::from_rgb(241, 239, 239));
        assert_eq!(
            Frame {
                active: false,
                ..light
            }
            .title(),
            Color32::from_rgb(231, 231, 230)
        );
    }
}
