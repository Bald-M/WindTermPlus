//! Radio buttons and sliding switches use independent coverage masks so
//! the selection, focus and disabled states can share the same outlines.
use super::{Color32, Rect, Ui, bitmap, egui, vec2};
use egui::ColorImage;

const DISABLED: Color32 = Color32::from_gray(85);

fn radio_image(side: usize, checked: bool, ink: Option<Color32>, light: bool) -> ColorImage {
    // Four channels per pixel: dark and light outlines, white disk, dot.
    // On a light background the fill goes under the anti-aliased outline.
    const SMALL: usize = 16 * 16 * 4;
    const GLYPHS: &[u8; SMALL * 5] = include_bytes!("../../../assets/icons/radio.a8");
    let data = if side == 16 {
        &GLYPHS[..SMALL]
    } else {
        &GLYPHS[SMALL..]
    };
    let mut image = ColorImage::filled([side; 2], Color32::TRANSPARENT);
    // A disabled ring has no white disk. Retain its premultiplied gray and
    // alpha independently, so it can be composited over either background.
    const RING: &[u8; SMALL * 5 / 2] = include_bytes!("../../../assets/icons/radio-disabled.ga8");
    let ring = &RING[if side == 16 { 0 } else { SMALL / 2 }..];
    for (i, &[dark, pale, fill, dot]) in data.as_chunks::<4>().0.iter().enumerate() {
        let pixel = &mut image.pixels[i];
        *pixel = match ink {
            None => {
                let gray = ring[2 * i];
                Color32::from_rgba_premultiplied(gray, gray, gray, ring[2 * i + 1])
            }
            Some(ink) if light => {
                Color32::from_white_alpha(fill).blend(ink.gamma_multiply_u8(pale))
            }
            Some(ink) => ink.gamma_multiply_u8(dark),
        };
        if checked {
            *pixel = pixel.blend(ink.unwrap_or(DISABLED).gamma_multiply_u8(dot));
        }
    }
    image
}

/// Disabled controls pass no foreground, even when the label has a distinct tint.
pub(in crate::ui) fn radio(ui: &Ui, row: Rect, checked: bool, ink: Option<Color32>, light: bool) {
    let scale = ui.ctx().pixels_per_point();
    if matches!(scale, 1. | 2.) {
        let side = 16 * scale as usize;
        let rect = Rect::from_min_size(row.left_center() + vec2(7., -8.), vec2(16., 16.));
        let key = egui::Id::new(("radio", side, checked, ink, light));
        bitmap(ui, rect, key, || radio_image(side, checked, ink, light));
    } else {
        let at = row.left_center() + vec2(14.5, 0.);
        if light && ink.is_some() {
            ui.painter().circle_filled(at, 6.75, Color32::WHITE);
        }
        let ink = ink.unwrap_or(DISABLED);
        ui.painter()
            .circle_stroke(at, 6.75, egui::Stroke::new(0.75_f32, ink));
        if checked {
            ui.painter().circle_filled(at, 4., ink);
        }
    }
}

fn switch_image(side: usize, on: bool, ink: Color32) -> ColorImage {
    // A 2:1 track followed by the square mask of the sliding thumb.
    const SMALL: usize = 16 * 16 * 3;
    const GLYPHS: &[u8; SMALL * 5] = include_bytes!("../../../assets/icons/switch.a8");
    let data = if side == 16 {
        &GLYPHS[..SMALL]
    } else {
        &GLYPHS[SMALL..]
    };
    let (track, thumb) = data.split_at(2 * side * side);
    let mut image = ColorImage::filled([2 * side, side], Color32::TRANSPARENT);
    for (pixel, &alpha) in image.pixels.iter_mut().zip(track) {
        *pixel = ink.gamma_multiply_u8(alpha);
    }
    let offset = if on { side } else { 0 };
    for (index, &alpha) in thumb.iter().enumerate() {
        let pixel = &mut image[(offset + index % side, index / side)];
        *pixel = pixel.blend(Color32::from_white_alpha(alpha));
    }
    image
}

pub(in crate::ui) fn switch(ui: &Ui, row: Rect, on: bool, dark: bool) {
    let track = Rect::from_min_size(row.left_center() - vec2(0., 8.), vec2(32., 16.));
    let ink = if on {
        Color32::from_rgb(0, 122, 204)
    } else {
        Color32::from_gray(if dark { 68 } else { 211 })
    };
    let scale = ui.ctx().pixels_per_point();
    if matches!(scale, 1. | 2.) {
        let side = 16 * scale as usize;
        let key = egui::Id::new(("switch", side, ink, on));
        bitmap(ui, track, key, || switch_image(side, on, ink));
    } else {
        ui.painter().rect_filled(track, 8., ink);
        ui.painter().circle_filled(
            track.center() + vec2(if on { 8. } else { -8. }, 0.),
            6.,
            Color32::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_radios_leave_the_paper_visible_inside_the_ring() {
        for (side, dark, pale) in [(16, 62, 144), (32, 58, 159)] {
            for (light, paper, edge) in [(false, 28, dark), (true, 236, pale)] {
                let image = radio_image(side, false, None, light);
                assert_eq!(image[(side / 2, side / 2)], Color32::TRANSPARENT);
                let sample = Color32::from_gray(paper).blend(image[(0, side / 2)]);
                assert_eq!(sample, Color32::from_gray(edge));
            }
        }
    }

    #[test]
    fn radio_preserves_the_ring_when_its_center_changes() {
        for side in [16, 32] {
            for light in [false, true] {
                let ink = if light {
                    Color32::BLACK
                } else {
                    Color32::from_gray(161)
                };
                let plain = radio_image(side, false, Some(ink), light);
                let active = radio_image(side, true, Some(ink), light);
                let center = (side / 2, side / 2);
                assert_eq!(
                    plain[center],
                    if light {
                        Color32::WHITE
                    } else {
                        Color32::TRANSPARENT
                    }
                );
                assert_eq!(active[center], ink);
                assert_eq!(active[(0, 0)], Color32::TRANSPARENT);
                let edge = (0, side / 2);
                assert_eq!(active[edge], plain[edge]);
                assert!((1..255).contains(&active[edge].a()));
            }
        }
    }

    #[test]
    fn thumb_moves_between_rounded_caps_without_covering_the_fringe() {
        let blue = Color32::from_rgb(0, 122, 204);
        let bg = Color32::from_gray(28);
        for side in [16, 32] {
            let left = (side / 2, side / 2);
            let right = (side + side / 2, side / 2);
            let on = switch_image(side, true, blue);
            let off = switch_image(side, false, Color32::from_gray(68));
            assert_eq!(on[left], blue);
            assert_eq!(on[right], Color32::WHITE);
            assert_eq!(off[left], Color32::WHITE);
            assert_eq!(off[right], Color32::from_gray(68));
            assert_eq!(on[(0, 0)], Color32::TRANSPARENT);
            let expected = if side == 16 {
                [1, 118, 196]
            } else {
                [1, 117, 195]
            };
            assert_eq!(bg.blend(on[(0, side / 2)]).to_array()[..3], expected);
        }
    }
}
