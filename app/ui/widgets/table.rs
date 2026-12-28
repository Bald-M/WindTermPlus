//! Shared shading for the 21-point property and file list headers.
use super::*;

// Each band ends at an exclusive half-point row. The recessed divider
// follows the gradient, including the half-point highlight along the top.
pub(in crate::ui) fn table_header(ui: &Ui, p: Palette, head: Rect, dividers: &[f32]) {
    const DARK: &[(usize, u8)] = &[(3, 62), (9, 36), (17, 35), (39, 34), (41, 20), (42, 33)];
    const LIGHT: &[(usize, u8)] = &[
        (5, 251),
        (8, 250),
        (11, 249),
        (14, 248),
        (17, 247),
        (20, 246),
        (21, 245),
        (23, 242),
        (26, 241),
        (29, 240),
        (33, 239),
        (36, 238),
        (37, 237),
        (38, 236),
        (39, 233),
        (41, 171),
        (42, 228),
    ];
    // A one-pixel highlight in the corner must not be antialiased again.
    let mut mesh = egui::Mesh::default();
    let retina = ui.ctx().pixels_per_point() > 1.;
    let bands = if p.dark { DARK } else { LIGHT };
    let mut top = head.top() + 1.;
    for &(end, tone) in bands {
        let bottom = head.top()
            + if retina {
                end as f32 * 0.5
            } else {
                end.div_ceil(2) as f32
            };
        if bottom <= top {
            continue;
        }
        let band = head.with_min_y(top).with_max_y(bottom);
        let base = Color32::from_gray(tone);
        mesh.add_colored_rect(band, base);
        top = bottom;
        if end > 39 {
            continue;
        }
        for &split in dividers {
            let center = if retina { split - 0.5 } else { split };
            let left = band.with_min_x(center - 1.).with_max_x(center);
            mesh.add_colored_rect(left, base.blend(Color32::from_white_alpha(30)));
            mesh.add_colored_rect(
                left.translate(vec2(1., 0.)),
                base.blend(Color32::from_black_alpha(40)),
            );
        }
    }
    if retina {
        let corners = dividers.iter().map(|x| x + 0.5).chain([head.right() - 1.5]);
        for x in corners {
            let at = pos2(x, head.bottom() - 1.5);
            let size = vec2(0.5, 0.5);
            let (upper, lower) = if p.dark { (33, 33) } else { (230, 228) };
            mesh.add_colored_rect(Rect::from_min_size(at, size), Color32::from_gray(upper));
            mesh.add_colored_rect(
                Rect::from_min_size(at + vec2(0., 0.5), size),
                Color32::from_gray(lower),
            );
            if p.dark {
                mesh.add_colored_rect(
                    Rect::from_min_size(pos2(x, head.top() + 1.), size),
                    Color32::from_gray(36),
                );
            }
        }
    }
    ui.painter().add(mesh);
}
