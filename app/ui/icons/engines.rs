//! Search provider marks on a 16-point canvas.
use super::*;
use crate::ui::theme::hex;
use egui::{Shape, Stroke, Vec2};

#[derive(Clone, Copy)]
pub(in crate::ui) enum Engine {
    Google,
    Bing,
    Github,
    Stackoverflow,
    Wikipedia,
    DuckDuckGo,
}

impl Engine {
    pub(in crate::ui) fn paint(self, ui: &Ui, at: Pos2, bg: Color32) {
        let p = ui.painter();
        let line = |a: Vec2, b: Vec2, width: f32, color| {
            p.line_segment([at + a, at + b], Stroke::new(width, color));
        };
        let polygon = |points: &[(f32, f32)], color| {
            p.add(Shape::convex_polygon(
                points.iter().map(|&(x, y)| at + vec2(x, y)).collect(),
                color,
                Stroke::NONE,
            ));
        };
        match self {
            Self::Google => {
                let arc = |start: i32, end: i32, color| {
                    let path = (start..=end)
                        .step_by(4)
                        .map(|a| at + Vec2::angled((a as f32).to_radians()) * 6.)
                        .collect();
                    p.add(Shape::line(path, Stroke::new(3_f32, hex(color))));
                };
                arc(-156, -44, 0xe94235);
                arc(154, 206, 0xfabb05);
                arc(50, 158, 0x34a853);
                arc(-10, 54, 0x4285f4);
                line(vec2(0., 0.), vec2(7., 0.), 3., hex(0x4285f4));
            }
            Self::Bing => {
                let teal = hex(0x008b86);
                polygon(&[(-6., -8.), (-2.5, -6.7), (-2.5, 7.5), (-6., 5.)], teal);
                polygon(&[(-2.5, 3.), (6., -1.), (6., 2.5), (-2.5, 7.5)], teal);
                polygon(&[(-1.5, -3.3), (6., -1.), (3.1, 0.9), (0., -0.3)], teal);
            }
            Self::Github => {
                p.circle_filled(at, 7.6, hex(0x2089c6));
                p.circle_filled(at + vec2(0., -0.3), 4.6, bg);
                for sign in [-1., 1.] {
                    polygon(&[(sign * 4., -5.), (sign, -3.), (sign * 4., -1.)], bg);
                }
                p.rect_filled(
                    Rect::from_center_size(at + vec2(0., 6.), vec2(4., 5.)),
                    0.8,
                    bg,
                );
                line(vec2(-1., 6.), vec2(-5., 3.5), 1., bg);
            }
            Self::Stackoverflow => {
                for i in 0..5 {
                    let angle = i as f32 * 0.31;
                    let mid = at + vec2(7., 4.5) + Vec2::angled(angle) * -7.;
                    let half = Vec2::angled(angle) * 3.8;
                    p.line_segment(
                        [mid - half, mid + half],
                        Stroke::new(1.6_f32, hex(0xf48120)),
                    );
                }
                p.add(Shape::line(
                    vec![
                        at + vec2(-5., 2.),
                        at + vec2(-5., 7.5),
                        at + vec2(5.5, 7.5),
                        at + vec2(5.5, 2.),
                    ],
                    Stroke::new(1.5_f32, hex(0xa6a6a6)),
                ));
            }
            Self::Wikipedia => {
                let ink = hex(0x292929);
                p.circle_filled(at, 7.5, hex(0xd5d5d5));
                for x in [-2., 2.] {
                    line(vec2(x - 3., -3.5), vec2(x, 4.), 1.3, ink);
                    line(vec2(x, 4.), vec2(x + 3., -3.5), 0.9, ink);
                }
                for x in [-5., 0., 5.] {
                    line(vec2(x - 1., -3.5), vec2(x + 1., -3.5), 0.9, ink);
                }
            }
            Self::DuckDuckGo => {
                p.circle_filled(at, 7.6, hex(0xe44920));
                p.circle_stroke(at, 6.1, Stroke::new(0.6_f32, hex(0xf9a87a)));
                p.circle_filled(at + vec2(-1., -2.), 3.7, Color32::WHITE);
                polygon(
                    &[(-4., -1.), (0., 0.), (3., 6.), (-1., 6.8)],
                    Color32::WHITE,
                );
                p.circle_filled(at + vec2(-1., -2.5), 0.62, bg);
                polygon(
                    &[(0., -0.5), (5.8, -1.3), (2., 1.2), (0., 1.5)],
                    hex(0xffbe00),
                );
                for d in [-2., 2.] {
                    polygon(&[(0., 4.), (d, 3.), (d, 5.)], hex(0x42ad35));
                }
            }
        }
    }
}
