//! The preferences frame has a two-tone rim aligned to the logical grid.
use eframe::egui::{self, Color32, ColorImage, Rect, Ui, pos2};

// Four points on each end, with a one-point strip to stretch between
// them. The leading and trailing pen edges have slightly different ink.
fn frame(dark: bool) -> ColorImage {
    let corner = if dark {
        [
            [29, 41, 44, 46],
            [44, 36, 27, 27],
            [44, 27, 28, 28],
            [46, 27, 28, 28],
        ]
    } else {
        [
            [226, 207, 210, 213],
            [205, 218, 227, 229],
            [210, 228, 233, 233],
            [213, 229, 233, 233],
        ]
    };
    let rim = if dark { [46, 27, 28] } else { [213, 230, 233] };
    let mut image = ColorImage::filled([9, 9], Color32::TRANSPARENT);
    for y in 0..9 {
        for x in 0..9 {
            let i = x.min(8 - x);
            let j = y.min(8 - y);
            let opposite = (x > 4) != (y > 4);
            let value = match (i, j) {
                (4, _) | (_, 4) => rim[i.min(j).min(2)],
                (0, 0) if opposite && dark => 28,
                _ if opposite && dark => corner[i][j],
                (0..=1, 1) if opposite => corner[j][i] + 1,
                _ => corner[j][i],
            };
            image[(x, y)] = Color32::from_gray(value);
        }
    }
    image
}

pub(super) fn paint(ui: &Ui, rect: Rect, dark: bool) {
    if !rect.is_positive() || !ui.is_rect_visible(rect) {
        return;
    }
    // Both native scales use a logical-pixel brush. Interpolate only
    // when a logical pixel cannot occupy an integer number of texels.
    let filter = if ui.ctx().pixels_per_point().fract() == 0. {
        egui::TextureOptions::NEAREST
    } else {
        egui::TextureOptions::LINEAR
    };
    let key = egui::Id::new(("preferences-frame", dark, filter));
    let texture = ui
        .data(|d| d.get_temp::<egui::TextureHandle>(key))
        .unwrap_or_else(|| {
            let handle = ui
                .ctx()
                .load_texture("preferences frame", frame(dark), filter);
            ui.data_mut(|d| d.insert_temp(key, handle.clone()));
            handle
        });
    let stops = |a: f32, b: f32| {
        let cap = 4_f32.min((b - a) / 2.);
        [a, a + cap, b - cap, b]
    };
    let xs = stops(rect.left(), rect.right());
    let ys = stops(rect.top(), rect.bottom());
    let uv = [0., 4. / 9., 5. / 9., 1.];
    let mut mesh = egui::Mesh::with_texture(texture.id());
    for y in 0..3 {
        for x in 0..3 {
            let dst = Rect::from_min_max(pos2(xs[x], ys[y]), pos2(xs[x + 1], ys[y + 1]));
            let src = Rect::from_min_max(pos2(uv[x], uv[y]), pos2(uv[x + 1], uv[y + 1]));
            mesh.add_rect_with_uv(dst, src, Color32::WHITE);
        }
    }
    ui.painter().add(mesh);
}

#[test]
fn the_two_rims_meet_on_opposite_diagonals() {
    for (dark, outer, inner, fill) in [(true, 46, 27, 28), (false, 213, 230, 233)] {
        let frame = frame(dark);
        for y in 0..9 {
            for x in 0..9 {
                assert_eq!(frame[(x, y)], frame[(8 - x, 8 - y)]);
            }
        }
        for (i, gray) in [outer, inner, fill].into_iter().enumerate() {
            assert_eq!(frame[(4, i)], Color32::from_gray(gray));
            assert_eq!(frame[(i, 4)], Color32::from_gray(gray));
        }
        assert_ne!(frame[(0, 1)], frame[(8, 1)]);
    }
}
