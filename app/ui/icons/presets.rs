//! Compact vector marks for the last two rows of the session icon picker.
use crate::ui::{
    theme::hex,
    widgets::{shell_icon, text},
};
use eframe::egui::{Align2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2, vec2};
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

pub(super) fn paint(ui: &Ui, at: Pos2, index: usize) {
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
            for sign in [-1., 1.] {
                dot(sign * 2.5, -0.3, 3.9, gray);
                dot(sign * 1.95, 3.85, 3.35, gray);
            }
            block(-3.5, -2., 7., 8., gray);
            fill(&[(0., -4.2), (0.8, -6.6), (3.6, -7.5), (2.6, -5.3)], gray);
            dot(6., -0.7, 2.2, 0x333333);
        }
        2 => {
            let lime = 0x97c52d;
            dot(0., -1.7, 4.5, lime);
            block(-4.5, -1.3, 9., 6.1, lime);
            for s in [-1., 1.] {
                line(s * 2.4, -4., s * 3.7, -7.5, 0.7, lime);
                dot(s * 2., -4.15, 0.53, black);
                line(s * 5.8, -1.6, s * 5.8, 3.2, 1.75, lime);
                line(s * 2.1, 3., s * 2.1, 7.5, 1.8, lime);
            }
            line(-4.7, -2., 4.7, -2., 0.65, 0x333333);
        }
        3 => {
            dot(0., -4., 3.25, black);
            dot(0., 1.5, 5.1, black);
            dot(0., 2., 3.7, 0xe8edf2);
            for s in [-1., 1.] {
                line(2.9 * s, -1., 6. * s, 4., 1.6, black);
                dot(s, -4., 0.75, white);
                line(2.3 * s, 5., 5.6 * s, 6.8, 2.5, 0xf9be14);
            }
            fill(&[(-1.9, -2.), (0., -3.3), (1.9, -2.), (0., -0.7)], 0xf9be14);
        }
        4 => {
            let orange = 0xdc4a29;
            dot(0., 0., 7.6, orange);
            ring(0., 0., 3.75, 1.75, white);
            for i in 0..3 {
                let d = Vec2::angled(TAU * i as f32 / 3.);
                let at = d * -5.7;
                dot(at.x, at.y, 1.93, orange);
                dot(at.x, at.y, 1.15, white);
                line(d.x * 2., d.y * 2., d.x * 5., d.y * 5., 0.8, orange);
            }
        }
        5 => {
            let path = (0..=66)
                .map(|n| {
                    let t = n as f32 / 66.;
                    at + vec2(0., -0.6)
                        + Vec2::angled(0.35 * TAU + (1. - t) * 1.53 * TAU) * (0.35 + 7.85 * t * t)
                })
                .collect();
            p.add(Shape::line(path, Stroke::new(1.1_f32, hex(0xd02454))));
        }
        6 => {
            for (i, color) in [
                0x262577, 0x262577, 0x9ccd2a, 0x9ccd2a, 0x932279, 0x932279, 0xefa724, 0xefa724,
            ]
            .into_iter()
            .enumerate()
            {
                let v = Vec2::angled(TAU * i as f32 / 8.);
                let t = v.rot90();
                let points = vec![
                    at,
                    at + v * 4. + t * 3.3,
                    at + v * 7.4,
                    at + v * 4. - t * 3.3,
                ];
                p.add(Shape::convex_polygon(
                    points,
                    hex(color),
                    Stroke::new(0.52_f32, Color32::WHITE),
                ));
            }
        }
        7 => {
            let green = 0x3ab276;
            dot(-3.8, 0.5, 3.4, green);
            dot(-3.7, 0.5, 1.9, black);
            dot(-3.2, 0.4, 1.1, green);
            fill(
                &[(-4., -2.8), (1., -3.6), (5.2, -2.9), (7.5, 0.3), (1.5, 0.3)],
                green,
            );
            line(-2., -1.9, 3., 2.7, 1.9, green);
            dot(4.4, -1.7, 0.9, white);
        }
        8 => {
            p.rect_stroke(
                Rect::from_center_size(at, vec2(15., 8.)),
                0.,
                Stroke::new(0.65_f32, hex(0x567f98)),
                eframe::egui::StrokeKind::Inside,
            );
            caption("KALI", 5.5, 0x527e99);
        }
        9 => {
            let blue = 0x4a86cf;
            for (x, y) in [(-4.8, -3.), (-2., -5.), (1., -6.), (4.8, -5.6)] {
                dot(x, y, 1.5, blue);
            }
            dot(-1., 2.8, 4.7, blue);
            line(-2., 0.5, 3., -1., 2.8, blue);
            dot(1.8, 2., 2.25, 0x333333);
        }
        10 => {
            block(5., -7.5, 2.5, 15., 0xe62129);
            for s in [-1., 1.] {
                fill(&[(-7.5, 7.5 * s), (5., 7.5 * s), (5., 5.1 * s)], 0xe62129);
            }
            fill(&[(-5., -5.), (3.3, -3.9), (3.3, 3.9), (-5., 5.)], 0xe62129);
        }
        11 => {
            block(-7.5, -5., 15., 10., 0xb6b6b7);
            block(-6.7, -4.2, 13.4, 8.4, 0x474443);
            caption(r"C:\_", 5., white);
        }
        12 => shell_icon(ui, at, "sh"),
        13 => {
            block(-7.5, -6., 15., 12., 0x232e3d);
            text(
                ui,
                at - vec2(0., 1.),
                Align2::CENTER_CENTER,
                "aws",
                7.,
                Color32::WHITE,
            );
            p.add(Shape::line(
                vec![
                    at + vec2(-6., 2.),
                    at + vec2(-2., 4.),
                    at + vec2(2., 4.),
                    at + vec2(6., 2.),
                ],
                Stroke::new(1_f32, hex(0xf39814)),
            ));
        }
        14 => {
            let blue = 0x036ab3;
            for (i, height) in [1, 2, 2, 3, 1].into_iter().enumerate() {
                for n in 0..height {
                    block(-6. + i as f32 * 2.1, -2. - n as f32 * 2.1, 1.7, 1.65, blue);
                }
            }
            fill(
                &[
                    (-7.5, 0.),
                    (5.5, 0.),
                    (3.7, 3.6),
                    (-0.5, 5.5),
                    (-4.5, 5.),
                    (-7., 3.),
                ],
                blue,
            );
            fill(
                &[(4., 0.), (4.8, -3.8), (6., -1.9), (7.8, -1.6), (5., 1.)],
                blue,
            );
        }
        15 => shell_icon(ui, at, "bash"),
        16 => {
            p.rect_filled(
                Rect::from_center_size(at, vec2(13., 12.)),
                2.,
                hex(0x373737),
            );
            for sign in [-1., 1.] {
                fill(&[(-3., 2.5 * sign), (5., 0.), (-1., 0.)], 0x39eb39);
            }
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
