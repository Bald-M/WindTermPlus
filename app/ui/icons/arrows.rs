//! Disclosure and spin controls share a pixel-aligned 45° wedge.
use super::*;

const DARK_SELECTION: Color32 = Color32::from_gray(136);

pub(in crate::ui) fn disclosure(ui: &Ui, at: Pos2, down: bool, selected: bool) {
    let ink = match (selected, ui.visuals().dark_mode) {
        (true, true) => DARK_SELECTION,
        (true, false) => Color32::from_gray(104),
        (false, _) => Color32::from_gray(127),
    };
    triangle(ui, at, down, ink);
}

fn wedge(height: usize, down: bool, ink: Color32) -> egui::ColorImage {
    let size = if down {
        [2 * height, height]
    } else {
        [height, 2 * height]
    };
    let mut image = egui::ColorImage::filled(size, Color32::TRANSPARENT);
    // A half-covered pixel on the selected dark row rounds the 51-level
    // background up to 26. White backgrounds round down to 127.
    let half = ink.gamma_multiply_u8(if ink == DARK_SELECTION { 127 } else { 128 });
    for y in 0..height {
        let end = 2 * height - y - 1;
        for x in y..=end {
            // The native 1x triangle includes its trailing pixel in full.
            let edge = x == y || (x == end && height != 4);
            let pos = if down { (x, y) } else { (y, x) };
            image[pos] = if edge { half } else { ink };
        }
    }
    image
}

pub(in crate::ui) fn triangle(ui: &Ui, at: Pos2, down: bool, ink: Color32) {
    let h = (4. * ui.ctx().pixels_per_point()).round().clamp(2., 20.) as usize;
    let size = if down { vec2(8., 4.) } else { vec2(4., 8.) };
    let key = egui::Id::new(("disclosure", h, down, ink));
    bitmap(ui, Rect::from_center_size(at, size), key, || {
        wedge(h, down, ink)
    });
}

fn order_wedge(h: usize, down: bool) -> egui::ColorImage {
    let mut image = wedge(h, true, Color32::from_gray(127));
    if !down {
        image.pixels.reverse();
    } else if h == 4 {
        // The trailing edge falls outside the short, half-point-offset
        // down arrow on the 1x grid.
        for y in 0..h {
            image[(2 * h - 1 - y, y)] = Color32::TRANSPARENT;
        }
    }
    image
}

pub(in crate::ui) fn order_arrow(ui: &Ui, at: Pos2, down: bool) {
    let scale = ui.ctx().pixels_per_point();
    let h = (4. * scale).round().clamp(2., 20.) as usize;
    let center = (at * scale).round() / scale;
    let key = egui::Id::new(("order-arrow", h, down));
    bitmap(
        ui,
        Rect::from_center_size(center, vec2(8., 4.)),
        key,
        || order_wedge(h, down),
    );
}

pub(in crate::ui) fn sort_arrow(ui: &Ui, at: Pos2, down: bool, text: Color32) {
    let scale = ui.ctx().pixels_per_point();
    let h = (4. * scale).round().clamp(2., 20.) as usize;
    let key = egui::Id::new(("sort-arrow", h, down, text));
    let center = (at * scale).round() / scale;
    bitmap(
        ui,
        Rect::from_center_size(center, vec2(8., 4.)),
        key,
        || {
            // Both the full and half-covered strokes show the header gradient.
            let mut image = wedge(h, true, text.gamma_multiply_u8(180));
            if !down {
                image
                    .pixels
                    .chunks_exact_mut(2 * h)
                    .for_each(|row| row.reverse());
                image.pixels.reverse();
            }
            image
        },
    );
}

pub(in crate::ui) fn recent_arrow(ui: &Ui, at: Pos2, ink: Color32) {
    if ui.ctx().pixels_per_point() != 1. {
        return triangle(ui, at, true, ink);
    }
    // On this toolbar the arrow sits half a point to the right of the
    // disclosure grid, putting partial coverage on the trailing edge.
    let rect = Rect::from_center_size(at.round(), vec2(8., 4.));
    bitmap(ui, rect, egui::Id::new(("recent-arrow", ink)), || {
        let mut arrow = wedge(4, true, ink);
        for y in 0..4 {
            arrow[(y, y)] = Color32::TRANSPARENT;
            arrow[(7 - y, y)] = ink.gamma_multiply_u8(128);
        }
        arrow
    });
}

fn spin(height: usize, down: bool) -> egui::ColorImage {
    let ink = Color32::from_gray(96);
    let mut image = wedge(height, true, ink);
    // A second hairline surrounds the filled triangle. The down arrow
    // has a slightly shallower right edge which crosses two pixels per
    // row. Pairs give the alpha and premultiplied luminance together.
    let aa = |(a, l)| Color32::from_rgba_premultiplied(l, l, l, a);
    let right: &[_] = if height == 8 {
        &[
            (52, 20),
            (57, 22),
            (68, 25),
            (81, 31),
            (94, 35),
            (108, 41),
            (122, 46),
            (139, 52),
        ]
    } else {
        &[(86, 30), (97, 37), (112, 42), (129, 49)]
    };
    let inner: &[_] = if height == 8 {
        &[
            (230, 87),
            (235, 88),
            (241, 90),
            (246, 93),
            (250, 94),
            (253, 95),
        ]
    } else {
        &[(251, 96), (253, 95)]
    };
    for y in 0..height {
        let end = 2 * height - 1 - y;
        let edge = match (height, down, y == 0) {
            (8, true, true) => (155, 57),
            (8, true, false) => (147, 55),
            (8, false, true) => (155, 58),
            (8, false, false) => (147, 56),
            (_, true, true) => (141, 53),
            (_, true, false) => (137, 52),
            (_, false, true) => (142, 53),
            (_, false, false) => (137, 51),
        };
        image[(y, y)] = aa(edge);
        image[(end, y)] = aa(if down { right[y] } else { edge });
        if down && let Some(&pixel) = inner.get(y) {
            image[(end - 1, y)] = aa(pixel);
        }
    }
    if !down {
        image.pixels.reverse();
    }
    image
}

pub(in crate::ui) fn spin_arrow(ui: &Ui, at: Pos2, down: bool) {
    let h = if ui.ctx().pixels_per_point() <= 1. {
        4
    } else {
        8
    };
    let key = egui::Id::new(("spin-arrow", h, down));
    bitmap(ui, Rect::from_center_size(at, vec2(8., 4.)), key, || {
        spin(h, down)
    });
}

#[test]
fn spin_edges_keep_their_coverage_on_inactive_fields() {
    let arrow = spin(8, true);
    for (base, inner, outer) in [(28, 92, 46), (51, 93, 62), (255, 104, 212)] {
        let paper = Color32::from_gray(base);
        assert_eq!(paper.blend(arrow[(12, 2)]).r(), inner);
        assert_eq!(paper.blend(arrow[(13, 2)]).r(), outer);
    }
}

#[test]
fn order_wedges_face_each_other_on_the_half_point_grid() {
    let up = order_wedge(4, false);
    let down = order_wedge(4, true);
    assert_eq!(up[(3, 0)].r(), 127);
    assert_eq!(up[(4, 0)].a(), 128);
    assert_eq!(down[(0, 0)].a(), 128);
    assert_eq!(down[(6, 0)].r(), 127);
    assert_eq!(down[(7, 0)].a(), 0);
    let mut up = order_wedge(8, false);
    up.pixels.reverse();
    assert_eq!(up, order_wedge(8, true));
}

#[test]
fn wedge_respects_the_trailing_edge_at_each_scale() {
    for height in [4, 6, 8] {
        let ink = Color32::from_gray(127);
        let image = wedge(height, true, ink);
        let selected = wedge(height, true, DARK_SELECTION);
        assert_eq!(Color32::from_gray(51).blend(selected[(0, 0)]).r(), 94);
        for y in 0..height {
            let left = image[(y, y)];
            assert_eq!(
                if height == 4 { ink } else { left },
                image[(2 * height - 1 - y, y)]
            );
            assert_eq!(Color32::from_gray(28).blend(left), Color32::from_gray(78));
            assert_eq!(Color32::WHITE.blend(left), Color32::from_gray(191));
        }
    }
}
