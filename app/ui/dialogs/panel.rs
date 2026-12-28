//! Rounded, titleless sheets and the session window share a continuous
//! outer curve, including where a protocol tab meets the window edge.
use eframe::egui::{self, Color32, ColorImage, Rect, Shape, Ui, pos2};

const RADIUS: f32 = 12.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Preferences,
    Window,
    Sheet,
    Outlined,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    Open,
    Square,
    Plain,
    Grip,
    Outlined,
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
        } else if edge == Edge::Grip {
            grip_dot(fill, x * 12 / side, y * 12 / side)
        } else {
            fill
        };
        image.pixels[i] = shadow.blend(ink.gamma_multiply_u8(alpha));
    }
    image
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

fn border(outlined: bool) -> Edge {
    if outlined {
        Edge::Outlined
    } else {
        Edge::Plain
    }
}

// A header owns its top corners. Don't composite a second copy of the
// frame underneath the translucent boundary.
pub(super) fn background(ui: &Ui, rect: Rect, fill: Color32, style: Style) -> Shape {
    let edge = border(style == Style::Outlined);
    let top = if style == Style::Preferences {
        edge
    } else {
        Edge::Open
    };
    let lower_right = if style == Style::Window && !ui.visuals().dark_mode {
        Edge::Grip
    } else {
        edge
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

pub(super) fn resize(ui: &mut Ui, bounds: Rect, form: &mut super::ConnectionForm) {
    let handle = Rect::from_min_max(bounds.max - egui::Vec2::splat(10.), bounds.max);
    let response = ui
        .interact(handle, ui.id().with("resize"), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    if response.dragged() {
        // The modal is center-anchored. Both sides move by the pointer delta.
        let limit = ui.ctx().content_rect().size() - egui::vec2(6., 23.);
        form.size = (bounds.size() + 2. * response.drag_delta())
            .min(limit)
            .max(egui::vec2(480., 360.));
        form.expanded = false;
        ui.ctx().request_repaint();
    }
}

pub(super) fn header(ui: &Ui, rect: Rect, fill: Color32, left: bool, right: bool, outlined: bool) {
    let split = rect.top() + RADIUS;
    ui.painter().rect_filled(rect.with_min_y(split), 0., fill);
    let edges = [left, right].map(|rounded| {
        if rounded {
            border(outlined)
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
}
