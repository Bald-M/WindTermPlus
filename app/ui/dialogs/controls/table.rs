//! The environment and search tables use the same two-column header.
use super::*;

// Each band ends at an exclusive half-point row. The recessed divider
// follows the gradient, including the half-point highlight along the top.
fn header(s: &Sheet<'_>, head: Rect, edge: f32) {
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
    let retina = s.ui.ctx().pixels_per_point() > 1.;
    let bands = if s.p.dark { DARK } else { LIGHT };
    let split = head.left() + edge;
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
        if end <= 39 {
            let center = if retina { split - 0.5 } else { split };
            let left = band.with_min_x(center - 1.).with_max_x(center);
            mesh.add_colored_rect(left, base.blend(Color32::from_white_alpha(30)));
            mesh.add_colored_rect(
                left.translate(vec2(1., 0.)),
                base.blend(Color32::from_black_alpha(40)),
            );
        }
        top = bottom;
    }
    if retina {
        for x in [split + 0.5, head.right() - 1.5] {
            let at = pos2(x, head.bottom() - 1.5);
            let size = vec2(0.5, 0.5);
            let (upper, lower) = if s.p.dark { (33, 33) } else { (230, 228) };
            mesh.add_colored_rect(Rect::from_min_size(at, size), Color32::from_gray(upper));
            mesh.add_colored_rect(
                Rect::from_min_size(at + vec2(0., 0.5), size),
                Color32::from_gray(lower),
            );
            if s.p.dark {
                mesh.add_colored_rect(
                    Rect::from_min_size(pos2(x, head.top() + 1.), size),
                    Color32::from_gray(36),
                );
            }
        }
    }
    s.ui.painter().add(mesh);
}

pub(in crate::ui::dialogs) fn property_table(
    s: &Sheet<'_>,
    table: Rect,
    titles: [&str; 2],
    populated: bool,
) -> (Rect, f32) {
    let p = s.ui.painter();
    // Leave one point for each outer border and the recessed divider.
    let edge = ((table.width() - 3.) * 0.5).floor();
    let head = table.with_max_y(table.top() + 21.);
    let foot = table.with_min_y(table.bottom() - 20.);
    p.rect_filled(table, 0., s.p.canvas);
    header(s, head, edge);
    outline(s.ui, table, s.p.line);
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
    for (offset, add) in [(10., true), (29., false)] {
        icons::table_sign(
            s.ui,
            foot.left_center() + vec2(offset, -0.5),
            add,
            populated,
        );
    }
    if populated {
        for (offset, down) in [(48.5, false), (67.5, true)] {
            icons::order_arrow(s.ui, foot.left_center() + vec2(offset, -0.5), down);
        }
    }
    let ink = if populated {
        s.p.text
    } else {
        disabled_text(s.p)
    };
    label(
        s.ui,
        foot.right_center() - vec2(53.125, 0.5),
        s.lang.pick("&Modify", "修改"),
        ink,
    );
    (foot, edge)
}
