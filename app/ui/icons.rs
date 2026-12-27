//! Small vector icons with fractional strokes. Rasterizing once per scale
//! avoids snapping the two edges of a thin outline to the same device pixel.
use ab_glyph_rasterizer::{Rasterizer, point};
use eframe::egui::{self, Color32, Pos2, Rect, Ui, pos2, vec2};

mod engines;
mod presets;
pub(super) mod session;
pub(super) use engines::Engine;
mod toolbar;
pub(super) use toolbar::{Symbol, draw};

fn checkbox_mask(side: usize, checked: bool) -> egui::ColorImage {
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

fn mask(path: Rasterizer, side: usize) -> egui::ColorImage {
    let mut bitmap = egui::ColorImage::filled([side, side], Color32::TRANSPARENT);
    path.for_each_pixel(|i, coverage| {
        let a = (coverage * 255.).round() as u8;
        bitmap.pixels[i] = Color32::from_rgba_premultiplied(a, a, a, a);
    });
    bitmap
}

pub fn checkbox(ui: &Ui, at: Pos2, checked: bool, ink: Color32) {
    let side = (24. * ui.ctx().pixels_per_point()).round().clamp(12., 120.) as usize;
    let id = egui::Id::new(("checkbox-mask", side, checked));
    show(ui, at, id, ink, || checkbox_mask(side, checked));
}

fn show(ui: &Ui, at: Pos2, id: egui::Id, ink: Color32, image: impl FnOnce() -> egui::ColorImage) {
    let cached = ui.data(|d| d.get_temp::<egui::TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let texture = ui
            .ctx()
            .load_texture("symbol", image(), egui::TextureOptions::NEAREST);
        ui.data_mut(|d| d.insert_temp(id, texture.clone()));
        texture
    });
    ui.painter().image(
        texture.id(),
        Rect::from_min_size(at, vec2(24., 24.)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        ink,
    );
}

#[derive(Clone, Copy, Hash)]
pub(super) enum ColorSymbol {
    Emoji(char),
    Folder,
}

pub fn color_symbol(ui: &Ui, center: Pos2, symbol: ColorSymbol, fallback: &str, tint: Color32) {
    #[cfg(target_os = "macos")]
    {
        let scale = ui.ctx().pixels_per_point().round().clamp(1., 4.) as usize;
        let id = egui::Id::new(("color-symbol", symbol, scale));
        let texture = ui
            .data(|d| d.get_temp::<Option<egui::TextureHandle>>(id))
            .unwrap_or_else(|| {
                let texture = match symbol {
                    ColorSymbol::Emoji(ch) => super::core_text::emoji(ch, scale),
                    ColorSymbol::Folder => super::core_text::folder(scale),
                }
                .map(|image| {
                    ui.ctx()
                        .load_texture("color symbol", image, egui::TextureOptions::LINEAR)
                });
                ui.data_mut(|d| d.insert_temp(id, texture.clone()));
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
    let _ = symbol;
    super::widgets::text(ui, center, egui::Align2::CENTER_CENTER, fallback, 14., tint);
}

pub fn triangle(ui: &Ui, at: Pos2, down: bool, tint: Color32) {
    let points = if down {
        [vec2(-4., -2.), vec2(4., -2.), vec2(0., 2.)]
    } else {
        [vec2(-2., -4.), vec2(-2., 4.), vec2(2., 0.)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        points.into_iter().map(|d| at + d).collect(),
        tint,
        egui::Stroke::NONE,
    ));
}
