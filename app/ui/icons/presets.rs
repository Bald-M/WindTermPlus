//! Small, transparent preset glyphs. Use the native strike on a matching
//! pixel grid and the scalable outlines for other zoom factors.
use crate::ui::{
    theme::hex,
    widgets::{shell_icon, text},
};
use ab_glyph_rasterizer::{Rasterizer, point};
use eframe::egui::{
    self, Align2, Color32, ColorImage, Id, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use std::f32::consts::TAU;

pub(super) const NAMES: [&str; 18] = [
    "Windows",
    "Apple",
    "Android",
    "Linux",
    "Ubuntu",
    "Debian",
    "CentOS",
    "openSUSE",
    "Kali",
    "GNOME",
    "WindTermPlus",
    "Command Prompt",
    "PowerShell",
    "AWS",
    "Docker",
    "Git Bash",
    "Terminal",
    "Window",
];

const COLUMNS: usize = 6;
const ROWS: usize = NAMES.len() / COLUMNS;

fn atlas(side: usize) -> Option<ColorImage> {
    let bytes: &[u8] = match side {
        16 => include_bytes!("../../../assets/icons/presets-16.png"),
        32 => include_bytes!("../../../assets/icons/presets-32.png"),
        _ => return None,
    };
    let image = eframe::icon_data::from_png_bytes(bytes).ok()?;
    let size = [image.width as usize, image.height as usize];
    (size == [side * COLUMNS, side * ROWS])
        .then(|| ColorImage::from_rgba_unmultiplied(size, &image.rgba))
}

const POWERSHELL: usize = 12;
const GIT_BASH: usize = 15;

pub(in crate::ui) fn fitted_shell(ui: &Ui, at: Pos2, shell: &str) -> bool {
    let index = match shell {
        "sh" => POWERSHELL,
        "bash" => GIT_BASH,
        _ => return false,
    };
    if ui.ctx().pixels_per_point() != 1. {
        return fitted(ui, at, index);
    }
    // At 1x the tree and tab strip have a sharper strike than the picker.
    let key = Id::new(("shell-glyph", index));
    super::bitmap(ui, Rect::from_center_size(at, vec2(16., 16.)), key, || {
        small_shell(index)
    });
    true
}

fn small_shell(index: usize) -> ColorImage {
    const LEN: usize = 16 * 16 * 4;
    const TILES: &[u8; 2 * LEN] = include_bytes!("../../../assets/icons/shell-16.rgba");
    let offset = usize::from(index == GIT_BASH) * LEN;
    ColorImage::from_rgba_premultiplied([16; 2], &TILES[offset..offset + LEN])
}

fn fitted(ui: &Ui, at: Pos2, index: usize) -> bool {
    let side = match ui.ctx().pixels_per_point() {
        1. => 16,
        2. => 32,
        _ => return false,
    };
    let key = Id::new(("preset-atlas", side));
    let tex = ui
        .data(|d| d.get_temp::<Option<egui::TextureHandle>>(key))
        .unwrap_or_else(|| {
            let texture = atlas(side).map(|sheet| {
                ui.ctx()
                    .load_texture("session presets", sheet, egui::TextureOptions::NEAREST)
            });
            ui.data_mut(|d| d.insert_temp(key, texture.clone()));
            texture
        });
    let Some(tex) = tex else {
        return false;
    };
    let size = vec2(1. / COLUMNS as f32, 1. / ROWS as f32);
    let uv = pos2(
        (index % COLUMNS) as f32 * size.x,
        (index / COLUMNS) as f32 * size.y,
    );
    ui.painter().image(
        tex.id(),
        Rect::from_center_size(at, vec2(16., 16.)),
        Rect::from_min_size(uv, size),
        Color32::WHITE,
    );
    true
}

/// Rasterize one possibly concave outline around the center of a 24-point canvas.
fn outline(vertices: &[(f32, f32)], side: usize) -> ColorImage {
    let mut raster = Rasterizer::new(side, side);
    let scale = side as f32 / 24.;
    let at = |(x, y): (f32, f32)| point((x + 12.) * scale, (y + 12.) * scale);
    let mut prev = vertices[vertices.len() - 1];
    for &next in vertices {
        raster.draw_line(at(prev), at(next));
        prev = next;
    }
    super::mask(raster, side)
}

/// Turn `(x, y, width)` nodes into the outline of a tapered stroke.
fn ribbon(nodes: &[(f32, f32, f32)]) -> Vec<(f32, f32)> {
    let edge = |i: usize, side: f32| {
        let (a, b) = (
            nodes[i.saturating_sub(1)],
            nodes[(i + 1).min(nodes.len() - 1)],
        );
        let (x, y, width) = nodes[i];
        let offset = vec2(b.0 - a.0, b.1 - a.1).normalized().rot90() * (side * width / 2.);
        (x + offset.x, y + offset.y)
    };
    let back = (0..nodes.len()).rev().map(|i| edge(i, -1.));
    (0..nodes.len()).map(|i| edge(i, 1.)).chain(back).collect()
}

pub(super) fn paint(ui: &Ui, at: Pos2, index: usize) {
    if fitted(ui, at, index) {
        return;
    }
    let p = ui.painter();
    let white = 0xfefefe;
    let black = 0x262f34;
    let dot = |x, y, r, ink| {
        p.circle_filled(at + vec2(x, y), r, hex(ink));
    };
    let line = |x, y, x2, y2, w: f32, ink| {
        p.line_segment(
            [at + vec2(x, y), at + vec2(x2, y2)],
            Stroke::new(w, hex(ink)),
        );
    };
    let block = |x, y, w, h, ink| {
        p.rect_filled(
            Rect::from_min_size(at + vec2(x, y), vec2(w, h)),
            0.,
            hex(ink),
        );
    };
    let fill = |vertices: &[(f32, f32)], ink| {
        let path = vertices.iter().map(|&(x, y)| at + vec2(x, y)).collect();
        p.add(Shape::convex_polygon(path, hex(ink), Stroke::NONE));
    };
    let ring = |x, y, radius, width: f32, ink| {
        p.circle_stroke(at + vec2(x, y), radius, Stroke::new(width, hex(ink)));
    };
    let caption = |s: &str, size, ink| {
        text(ui, at, Align2::CENTER_CENTER, s, size, hex(ink));
    };
    let shape = |layer: usize, ink, vertices: &[(f32, f32)]| {
        let scale = ui.ctx().pixels_per_point();
        let center = (at * scale).round() / scale;
        let side = (24. * scale).round().clamp(12., 120.) as usize;
        let id = Id::new(("preset-mask", index, layer, side));
        super::show(ui, center - vec2(12., 12.), id, hex(ink), || {
            outline(vertices, side)
        });
    };
    match index {
        0 => {
            for (a, b) in [(-7.5, -1.), (-0.5, 7.5)] {
                for side in [-1., 1.] {
                    fill(
                        &[
                            (a, side * 0.35),
                            (b, side * 0.35),
                            (b, side * (6.3 + b * 0.16)),
                            (a, side * (6.3 + a * 0.16)),
                        ],
                        0x1c75bc,
                    );
                }
            }
        }
        1 => {
            let gray = 0x808080;
            shape(
                1,
                gray,
                &[
                    (-4., -3.5),
                    (-2.5, -4.),
                    (-1.2, -3.7),
                    (0., -3.),
                    (1.2, -3.4),
                    (2.5, -4.),
                    (4., -3.8),
                    (5.6, -2.6),
                    (4.7, -1.5),
                    (4.2, 0.),
                    (4.4, 1.8),
                    (5.2, 2.9),
                    (6.1, 3.6),
                    (5.4, 5.3),
                    (4.2, 7.),
                    (3.2, 7.5),
                    (2., 7.3),
                    (0.6, 6.7),
                    (-0.6, 6.9),
                    (-2., 7.5),
                    (-3., 7.3),
                    (-4.3, 5.8),
                    (-5.5, 3.5),
                    (-6., 1.),
                    (-5.9, -1.),
                    (-5.2, -2.5),
                ],
            );
            shape(
                2,
                gray,
                &[
                    (0.2, -4.),
                    (0.3, -5.5),
                    (1.2, -6.8),
                    (2.9, -7.6),
                    (2.9, -6.),
                    (2., -4.7),
                    (1., -4.),
                ],
            );
        }
        2 => {
            let lime = 0x97c52d;
            shape(
                1,
                lime,
                &[
                    (-4., -3.25),
                    (-3.9, -4.3),
                    (-3.2, -5.5),
                    (-1.8, -6.5),
                    (2., -6.5),
                    (3.4, -5.5),
                    (4.1, -4.3),
                    (4.2, -3.25),
                ],
            );
            line(-2., -6.3, -2.5, -7.5, 0.5, lime);
            line(2.2, -6.3, 2.8, -7.5, 0.5, lime);
            for x in [-1.8, 2.] {
                dot(x, -5., 0.45, 0x333333);
            }
            block(-4., -2.5, 8.2, 7., lime);
            for (x, w) in [(-6.3, 1.8), (5., 1.5)] {
                block(x, -2.5, w, 5.2, lime);
            }
            for x in [-2.5, 1.] {
                block(x, 4.5, 1.6, 3., lime);
            }
        }
        3 => {
            let gold = 0xf9be14;
            shape(
                1,
                black,
                &[
                    (-1.5, -7.),
                    (0., -7.6),
                    (1.5, -7.2),
                    (2.3, -6.),
                    (2.5, -3.),
                    (3.5, -1.),
                    (4.5, 0.5),
                    (5.3, 2.),
                    (5.4, 3.2),
                    (4., 4.),
                    (2., 6.3),
                    (-1.3, 6.3),
                    (-2.5, 4.5),
                    (-4., 2.5),
                    (-3.7, 1.),
                    (-2.3, -1.),
                    (-1.7, -2.5),
                    (-2., -5.5),
                ],
            );
            shape(
                2,
                0xe8edf2,
                &[
                    (-1.3, -2.4),
                    (1.5, -2.4),
                    (2.3, -0.7),
                    (3., 1.),
                    (3.5, 2.5),
                    (2.5, 4.5),
                    (2., 5.9),
                    (-0.8, 5.9),
                    (-2.2, 3.8),
                    (-3.4, 2.2),
                    (-2.8, 0.7),
                    (-1.5, -1.2),
                ],
            );
            dot(-1., -4.9, 0.6, 0xe8edf2);
            dot(1., -4.8, 0.65, 0xe8edf2);
            dot(0.8, -4.4, 0.3, black);
            shape(
                3,
                gold,
                &[
                    (-1.5, -3.4),
                    (-0.5, -4.),
                    (0.6, -4.),
                    (1.5, -3.4),
                    (0.5, -2.1),
                    (-0.8, -2.1),
                ],
            );
            shape(
                4,
                gold,
                &[
                    (-6.3, 4.1),
                    (-4.5, 2.6),
                    (-3.6, 2.6),
                    (-2.5, 4.),
                    (-1.5, 5.7),
                    (-1.5, 7.2),
                    (-2.5, 7.6),
                    (-4., 7.),
                    (-6.4, 6.6),
                    (-6.1, 5.2),
                ],
            );
            shape(
                5,
                gold,
                &[
                    (2.5, 3.2),
                    (3.5, 3.9),
                    (5.3, 3.3),
                    (5.6, 4.5),
                    (6.4, 5.2),
                    (5., 6.5),
                    (3.8, 7.5),
                    (2.1, 7.4),
                    (2., 5.5),
                ],
            );
        }
        4 => {
            let orange = 0xdc4a29;
            dot(0., 0., 7.6, orange);
            ring(0., 0., 3.65, 1.65, white);
            for i in 0..3 {
                let d = Vec2::angled(TAU * i as f32 / 3.);
                let at = d * -5.4;
                dot(at.x, at.y, 1.5, orange);
                dot(at.x, at.y, 1.05, white);
                line(d.x * 2., d.y * 2., d.x * 5., d.y * 5., 0.55, orange);
            }
        }
        5 => {
            let red = 0xd02454;
            shape(
                1,
                red,
                &ribbon(&[
                    (0., 7.6, 0.3),
                    (-2., 6.5, 0.7),
                    (-3.8, 4.6, 0.8),
                    (-5., 2.3, 0.9),
                    (-5.6, -0.5, 0.9),
                    (-5.3, -2.9, 1.),
                    (-4.2, -5., 1.2),
                    (-2.4, -6.4, 1.3),
                    (0., -7., 1.1),
                    (2.3, -6.6, 1.),
                    (4.2, -5.4, 1.1),
                    (5.4, -3.3, 1.),
                    (5.5, -1.3, 0.9),
                    (4.8, 0.5, 0.7),
                    (3.6, 1.7, 0.7),
                    (1.8, 2.3, 0.7),
                    (0.2, 1.7, 0.6),
                    (-0.9, 0.3, 0.6),
                    (-1.3, -1., 0.6),
                    (-0.8, -2.4, 0.5),
                    (0.2, -3.1, 0.5),
                    (1.5, -3.4, 0.4),
                ]),
            );
            dot(3.1, -1.4, 0.2, red);
            dot(1.6, 0.7, 0.25, red);
        }
        6 => {
            // Four arms and four square corners cycle through the same colors.
            let colors = [0xefa724, 0x932279, 0x262577, 0x9ccd2a];
            let turned = |v: Vec2, n: usize| (0..n).fold(v, |v, _| v.rot90());
            let quad = |points: [Vec2; 4], n: usize, ink| {
                fill(&points.map(|v| turned(v, n)).map(|v| (v.x, v.y)), ink);
            };
            fill(&[(0., -7.5), (7.5, 0.), (0., 7.5), (-7.5, 0.)], white);
            block(-5.4, -5.4, 10.8, 10.8, white);
            for (n, color) in [colors[0], colors[1], colors[3], colors[2]]
                .into_iter()
                .enumerate()
            {
                let tip = [
                    vec2(0., -6.9),
                    vec2(1.3, -5.6),
                    vec2(0., -5.4),
                    vec2(-1.3, -5.6),
                ];
                quad(tip, n, color);
                quad(
                    [
                        vec2(-0.25, -5.6),
                        vec2(0.25, -5.6),
                        vec2(0.25, -0.6),
                        vec2(-0.25, -0.6),
                    ],
                    n,
                    color,
                );
            }
            for (n, color) in [colors[1], colors[3], colors[2], colors[0]]
                .into_iter()
                .enumerate()
            {
                quad(
                    [
                        vec2(0.6, -5.),
                        vec2(5., -5.),
                        vec2(5., -0.6),
                        vec2(0.6, -0.6),
                    ],
                    n,
                    color,
                );
                for side in [-0.4, 0.4] {
                    let [a, b] = [vec2(0.8 + side, -0.8 + side), vec2(3.8 + side, -3.8 + side)]
                        .map(|v| turned(v, n));
                    line(a.x, a.y, b.x, b.y, 0.4, white);
                }
            }
        }
        7 => {
            let green = 0x3ab276;
            shape(
                1,
                green,
                &[
                    (-6.6, -1.),
                    (-5.6, -2.3),
                    (-3.5, -3.4),
                    (0., -3.6),
                    (2., -3.4),
                    (3.8, -2.6),
                    (4.1, -3.6),
                    (5.3, -3.3),
                    (7., -2.2),
                    (7.6, -0.6),
                    (6.6, 0.6),
                    (5., 0.9),
                    (3.6, 1.),
                    (4.4, 2.),
                    (4.4, 2.5),
                    (3., 2.4),
                    (2.4, 1.4),
                    (0., 1.5),
                    (1., 2.1),
                    (0.8, 2.5),
                    (-0.9, 2.4),
                    (-1.5, 1.2),
                    (-2., 0.1),
                    (-2.9, -0.6),
                    (-4.4, -0.9),
                    (-5.6, -0.4),
                ],
            );
            shape(
                2,
                green,
                &ribbon(&[
                    (-4.4, 1.9, 0.5),
                    (-5., 1.2, 0.8),
                    (-4.5, 0.5, 0.7),
                    (-3.4, 0.6, 0.7),
                    (-2.7, 1.6, 0.9),
                    (-3., 2.8, 1.),
                    (-4.2, 3.4, 1.),
                    (-5.6, 3., 1.1),
                    (-6.6, 1.8, 1.2),
                    (-6.9, 0.2, 1.2),
                    (-6.3, -1.1, 1.3),
                ]),
            );
            dot(6.4, -1.5, 0.8, white);
            dot(6.3, -1.4, 0.35, green);
        }
        8 => {
            p.rect_stroke(
                Rect::from_center_size(at, vec2(15., 8.)),
                0.,
                Stroke::new(0.65_f32, hex(0x567f98)),
                eframe::egui::StrokeKind::Inside,
            );
            caption("KALI", 4.8, 0x527e99);
        }
        9 => {
            let blue = 0x4a86cf;
            for (x, y, w, h) in [
                (-5.2, -2.7, 0.85, 1.3),
                (-3., -4.5, 1., 1.4),
                (-0.1, -5.3, 1., 1.75),
            ] {
                p.add(eframe::egui::epaint::EllipseShape::filled(
                    at + vec2(x, y),
                    vec2(w, h),
                    hex(blue),
                ));
            }
            shape(
                1,
                blue,
                &[
                    (2.1, -3.5),
                    (2., -5.),
                    (3.2, -6.7),
                    (5., -7.7),
                    (6.2, -7.3),
                    (6.2, -6.),
                    (5.3, -4.4),
                    (3.8, -3.1),
                    (2.6, -3.),
                ],
            );
            shape(
                2,
                blue,
                &[
                    (-0.5, -2.5),
                    (1.8, -2.6),
                    (3.4, -2.),
                    (4.1, -0.8),
                    (3.8, 0.3),
                    (2.4, 1.7),
                    (0.6, 2.9),
                    (-0.6, 3.8),
                    (-0.8, 4.8),
                    (-0.2, 5.5),
                    (1., 5.4),
                    (1.8, 4.3),
                    (2.6, 3.6),
                    (3.6, 3.5),
                    (4.4, 4.2),
                    (4.2, 5.6),
                    (3., 7.),
                    (1., 7.7),
                    (-1.2, 7.4),
                    (-3.2, 6.),
                    (-4.5, 4.1),
                    (-5., 1.9),
                    (-4.6, 0.1),
                    (-3.4, -1.2),
                    (-1.8, -2.2),
                ],
            );
        }
        10 => {
            block(5., -7.5, 2.5, 15., 0xe62129);
            for s in [-1., 1.] {
                fill(&[(-7.5, 7.5 * s), (5., 7.5 * s), (5., 5.1 * s)], 0xe62129);
            }
            fill(
                &[(-5.6, -5.3), (3.7, -4.5), (3.7, 4.5), (-5.6, 5.6)],
                0xe62129,
            );
        }
        11 => {
            block(-7.5, -5., 15., 10., 0xb6b6b7);
            block(-6.6, -4.2, 13.1, 8.6, 0x474443);
            for (x, y, w, h) in [
                (-5., -1.7, 1., 3.4),
                (-4.6, -2., 1.7, 0.9),
                (-4.6, 1., 1.7, 1.),
                (-1.9, -0.6, 0.8, 0.8),
                (-1.9, 1., 0.8, 1.),
                (2., 1.5, 3.5, 0.8),
            ] {
                block(x, y, w, h, white);
            }
            line(-0.3, -2., 1.1, 2., 0.8, white);
        }
        POWERSHELL => shell_icon(ui, at, "sh"),
        13 => {
            block(-7.5, -6., 15., 12., 0x232e3d);
            text(
                ui,
                at - vec2(-0.2, 1.8),
                Align2::CENTER_CENTER,
                "aws",
                7.5,
                Color32::WHITE,
            );
            let orange = 0xf39814;
            shape(
                1,
                orange,
                &ribbon(&[
                    (-6.5, 1.6, 0.4),
                    (-4., 2.9, 0.8),
                    (-1.5, 3.6, 1.),
                    (1., 3.7, 1.),
                    (3.5, 3.1, 0.8),
                    (5.4, 2.3, 0.4),
                ]),
            );
            shape(
                2,
                orange,
                &ribbon(&[
                    (4.6, 1.5, 0.4),
                    (5.8, 1.2, 0.6),
                    (6.7, 1.4, 0.6),
                    (6.4, 3.3, 0.4),
                ]),
            );
        }
        14 => {
            let blue = 0x036ab3;
            for (x, height) in [(-6., 1), (-4.5, 2), (-2.5, 2), (-0.5, 3), (1.4, 1)] {
                for n in 0..height {
                    block(x, -1.9 - n as f32 * 1.6, 1.45, 1.4, blue);
                }
            }
            shape(
                1,
                blue,
                &[
                    (-7.5, 0.),
                    (3.9, 0.),
                    (4.2, -1.),
                    (3.7, -1.8),
                    (4.1, -2.9),
                    (5.2, -2.2),
                    (5.5, -1.5),
                    (6.8, -1.6),
                    (7.5, -1.),
                    (6.9, 0.),
                    (5.4, 0.5),
                    (4.6, 2.),
                    (3., 3.8),
                    (0.8, 5.),
                    (-2., 5.5),
                    (-4.5, 4.9),
                    (-6.3, 3.6),
                    (-7.3, 1.8),
                ],
            );
        }
        GIT_BASH => shell_icon(ui, at, "bash"),
        16 => {
            p.rect_filled(
                Rect::from_center_size(at, vec2(13., 12.)),
                2.,
                hex(0x373737),
            );
            line(-4.4, -5.8, 2.3, -5.8, 0.45, 0x777777);
            line(-5.6, -4.7, -4.5, -5.8, 0.45, 0x909090);
            line(-5.8, -4., -5.8, 2., 0.45, 0x4d4d4d);
            line(-3., 4.2, 1.4, 4.2, 0.45, 0x707070);
            shape(
                1,
                0x39eb39,
                &[
                    (-2., -2.1),
                    (0.8, -1.9),
                    (6.5, 0.),
                    (0.8, 1.6),
                    (-2., 2.4),
                    (-0.4, 0.1),
                ],
            );
        }
        17 => {
            p.rect_filled(
                Rect::from_center_size(at, vec2(16., 16.)),
                1.5,
                hex(0x808080),
            );
            line(0., 0., 8., 0., 0.7, 0x333333);
            line(0., -8., 0., 7., 0.7, 0x333333);
            line(-7.5, 7.5, 7.5, 7.5, 1., 0x1bb91f);
        }
        _ => unreachable!("validated session icon"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(sheet: &ColorImage, side: usize, i: usize) -> ColorImage {
        sheet.region_by_pixels([(i % COLUMNS) * side, (i / COLUMNS) * side], [side, side])
    }

    #[test]
    fn shell_edges_survive_the_selected_row_and_the_dark_panel() {
        let small = small_shell(POWERSHELL);
        assert_eq!(small[(1, 8)].to_array(), [1, 10, 17, 24]);
        assert_eq!(
            small_shell(GIT_BASH)[(7, 1)].to_array(),
            [255, 128, 128, 255]
        );
        let sheet = atlas(32).unwrap();
        let sh = tile(&sheet, 32, POWERSHELL);
        let bash = tile(&sheet, 32, GIT_BASH);
        assert_eq!(
            Color32::from_gray(40).blend(sh[(8, 6)]),
            Color32::from_rgb(29, 77, 115)
        );
        assert_eq!(
            Color32::from_gray(28).blend(bash[(14, 6)]),
            Color32::from_rgb(249, 125, 125)
        );
    }

    #[test]
    fn preset_strikes_have_transparent_corners_and_crisp_details() {
        for side in [16, 32] {
            let sheet = atlas(side).unwrap();
            for (i, name) in NAMES.iter().enumerate() {
                let glyph = tile(&sheet, side, i);
                assert_eq!(glyph.size, [side, side]);
                assert!(glyph.pixels.iter().any(|p| p.a() > 128), "{name}");
                assert!(glyph.pixels.iter().any(|p| p.a() > 0 && p.a() < 255));
                assert!(glyph[(0, 0)].a() < 255);
            }
        }
        let window = tile(&atlas(16).unwrap(), 16, 0);
        let edge = window[(6, 10)];
        assert_eq!(
            Color32::from_gray(51).blend(edge),
            Color32::from_rgb(36, 91, 135)
        );
        assert_eq!(Color32::WHITE.blend(edge), Color32::from_rgb(114, 169, 213));
    }
}
