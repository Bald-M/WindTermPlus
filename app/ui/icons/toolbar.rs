//! Workbench symbols use a common 24-point canvas. Vector geometry keeps
//! single-point strokes crisp at both Retina and non-Retina scales.
use super::*;
use egui::Vec2;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::ui) enum Symbol {
    Settings,
    Close,
    CloseTab,
    Menu,
    Plus,
    Find,
    Layout,
    Focus,
    Tunnels,
    Dots,
    Info,
    Chevron,
    Up,
    Reload,
    Sync,
    Command,
    New,
    Disconnect,
    Connect,
    Tray,
    FolderArrow,
    Pin,
    PinBase,
    ClearPath,
    Square,
    Circle,
    Pinwheel,
    Star,
    Marker,
    Plane,
    Bookmark,
    Wifi,
    Heart,
}

struct Pen {
    raster: Rasterizer,
    scale: f32,
}

impl Pen {
    fn polygon(&mut self, vertices: &[Vec2]) {
        let at = |v: Vec2| point((v.x + 12.) * self.scale, (v.y + 12.) * self.scale);
        let mut prev = at(vertices[vertices.len() - 1]);
        for v in vertices {
            let next = at(*v);
            self.raster.draw_line(prev, next);
            prev = next;
        }
    }

    fn line(&mut self, a: Vec2, b: Vec2, width: f32) {
        let d = (b - a).normalized();
        let offset = vec2(-d.y, d.x) * (width / 2.);
        self.polygon(&[a - offset, b - offset, b + offset, a + offset]);
    }

    fn stroke(&mut self, points: &[Vec2]) {
        for ends in points.windows(2) {
            self.line(ends[0], ends[1], 1.);
        }
    }

    fn arc(&mut self, at: Vec2, r: f32, range: std::ops::RangeInclusive<f32>, width: f32) {
        let (start, stop) = range.into_inner();
        let steps = ((stop - start) * r * self.scale).ceil().max(4.) as usize;
        let mut vertices = Vec::with_capacity((steps + 1) * 2);
        let unit = |i| Vec2::angled(start + (stop - start) * i as f32 / steps as f32);
        for i in 0..=steps {
            vertices.push(at + unit(i) * (r + width / 2.));
        }
        for i in (0..=steps).rev() {
            vertices.push(at + unit(i) * (r - width / 2.));
        }
        self.polygon(&vertices);
    }
    fn ring(&mut self, at: Vec2, r: f32, width: f32) {
        self.arc(at, r, 0.0..=TAU, width);
    }
    fn dot(&mut self, at: Vec2, r: f32) {
        self.ring(at, r / 2., r);
    }
    fn frame(&mut self, at: Vec2, w: f32, h: f32, width: f32) {
        for sign in [-1., 1.] {
            self.line(at + vec2(-w, sign * h), at + vec2(w, sign * h), width);
            self.line(at + vec2(sign * w, -h), at + vec2(sign * w, h), width);
        }
    }
    fn plus(&mut self, at: Vec2, len: f32, width: f32) {
        for v in [vec2(len, 0.), vec2(0., len)] {
            self.line(at - v, at + v, width);
        }
    }
    fn cross(&mut self, at: Vec2, len: f32, width: f32) {
        for sign in [-1., 1.] {
            let v = vec2(len, len * sign);
            self.line(at - v, at + v, width);
        }
    }

    fn draw(&mut self, symbol: Symbol) {
        use Symbol::*;
        let origin = Vec2::ZERO;
        let mid = vec2(0.25, 0.25);
        match symbol {
            Square => self.polygon(&[vec2(-4., -4.), vec2(4., -4.), vec2(4., 4.), vec2(-4., 4.)]),
            Circle => self.dot(origin, 4.5),
            Pinwheel => {
                for n in 0..4 {
                    let d = Vec2::angled(n as f32 * PI / 2.);
                    let mut blade = vec![mid];
                    for i in 0..=12 {
                        let a = PI * i as f32 / 12.;
                        blade.push(mid + d * (2.5 + 2.5 * a.cos()) + d.rot90() * (2. * a.sin()));
                    }
                    self.polygon(&blade);
                }
            }
            Star => {
                let mut star = [origin; 10];
                for (i, point) in star.iter_mut().enumerate() {
                    let angle = -PI / 2. + i as f32 * PI / 5.;
                    *point = mid + Vec2::angled(angle) * if i % 2 == 0 { 5.3 } else { 2. };
                }
                self.polygon(&star);
            }
            Marker => {
                self.dot(vec2(0., -1.8), 3.2);
                self.polygon(&[vec2(-2.9, -0.4), vec2(2.9, -0.4), vec2(0., 5.)]);
            }
            Plane => self.polygon(&[
                vec2(-4.7, -0.5),
                vec2(4.9, -4.9),
                vec2(0.3, 5.),
                vec2(-0.6, 0.6),
            ]),
            Bookmark => self.polygon(&[
                vec2(-2.5, 5.),
                vec2(-2.5, -2.5),
                vec2(0., -4.5),
                vec2(2.5, -2.5),
                vec2(2.5, 5.),
                vec2(0., 2.5),
            ]),
            Wifi => {
                let at = vec2(0., 3.);
                for radius in [3.7, 6.1] {
                    self.arc(at, radius, -0.78 * PI..=-0.22 * PI, 1.45);
                }
                self.dot(vec2(0., 2.1), 1.2);
            }
            Heart => {
                for x in [-2., 2.] {
                    self.dot(vec2(x, -1.9), 2.6);
                }
                self.polygon(&[vec2(-4., -0.1), vec2(4., -0.1), vec2(0., 5.)]);
            }
            Settings => {
                self.ring(mid, 3., 1.);
                for n in 0..8 {
                    let d = Vec2::angled(n as f32 * PI / 4.);
                    self.line(mid + 3.4 * d, mid + 4.96 * d, 1.);
                }
            }
            Close => self.cross(mid, 2.95, 1.),
            CloseTab => self.cross(origin, 3.65, 1.15),
            Menu => {
                for y in [-2.25, 0.25, 2.75] {
                    self.line(vec2(-3.25, y), vec2(3.25, y), 1.);
                }
            }
            Plus => self.plus(mid, 3.75, 1.),
            Find => {
                self.ring(vec2(-1., -1.2), 3.42, 1.);
                self.line(vec2(1.45, 1.2), vec2(4.8, 4.2), 1.);
            }
            Focus => {
                self.frame(mid, 1.9, 1.9, 1.);
                for x in [-1., 1.] {
                    for y in [-1., 1.] {
                        let corner = mid + vec2(4.2 * x, 4.2 * y);
                        self.line(corner, corner - vec2(2.65 * x, 0.), 1.);
                        self.line(corner, corner - vec2(0., 2.65 * y), 1.);
                    }
                }
            }
            Layout => {
                self.frame(vec2(0., 0.25), 4.25, 4.25, 1.);
                self.line(vec2(-4., -1.5), vec2(4., -1.5), 1.);
            }
            Tunnels => {
                for at in [vec2(-2.8, 3.25), vec2(2.9, -3.5), vec2(2.9, 0.)] {
                    self.ring(at, 0.94, 0.98);
                }
                self.line(vec2(-2.8, 2.45), vec2(-2.8, -2.), 1.);
                self.arc(vec2(-1.3, -2.), 1.5, PI..=PI * 1.5, 1.);
                self.line(vec2(-1.3, -3.5), vec2(2., -3.5), 1.);
                self.line(vec2(-2.8, 0.), vec2(2., 0.), 1.);
            }
            Dots => {
                for y in [-5.25, 0.25, 5.75] {
                    self.dot(vec2(0.25, y), 1.18);
                }
            }
            Info => {
                self.ring(mid, 7.15, 1.);
                self.line(vec2(0.25, -1.5), vec2(0.25, 4.8), 1.95);
                self.dot(vec2(0.25, -3.75), 0.95);
            }
            Chevron => {
                for sign in [-1., 1.] {
                    self.line(vec2(4. * sign, -1.75), vec2(-0.15 * sign, 2.25), 1.);
                }
            }
            Up => {
                self.line(vec2(0.25, -7.), vec2(0.25, 7.25), 1.);
                for sign in [-1., 1.] {
                    self.line(
                        vec2(0.25 + 4.25 * sign, -3.),
                        vec2(0.25 - 0.18 * sign, -7.5),
                        1.,
                    );
                }
            }
            Reload => {
                let at = vec2(-1., 0.);
                self.arc(at, 6.45, 0.52..=TAU - 0.62, 1.);
                self.line(vec2(4.5, -3.1), vec2(4.5, -6.7), 1.);
                self.line(vec2(1.1, -3.6), vec2(5., -3.6), 1.);
            }
            Sync => {
                for sign in [-1., 1.] {
                    let start = if sign < 0. { 2.48 } else { -0.66 };
                    let end = if sign < 0. { 1.5 * PI } else { PI / 2. };
                    self.arc(mid, 5.5, start..=end, 1.);
                    for arm in [-1., 1.] {
                        self.line(
                            mid + vec2(-0.18 * sign, 5.5 * sign),
                            mid + vec2(2.05 * sign, 5.5 * sign + arm * 2.),
                            1.,
                        );
                    }
                }
            }
            Command => {
                for sign in [-1., 1.] {
                    self.line(
                        mid + vec2(-3., sign * 1.45),
                        mid + vec2(3., sign * 1.45),
                        1.38,
                    );
                    self.line(
                        mid + vec2(sign * 1.45, -3.),
                        mid + vec2(sign * 1.45, 3.),
                        1.38,
                    );
                }
                for i in 0..4 {
                    let start = PI / 2. * i as f32;
                    let center = mid + Vec2::angled(start + PI / 4.) * 4.3;
                    self.arc(center, 1.59, start + PI * 1.5..=start + PI * 3., 1.38);
                }
            }
            New | Disconnect | Connect => {
                let left = -5.75;
                let right = 4.25;
                let top = -5.5;
                self.line(vec2(left, top + 1.), vec2(left, 6.7), 0.95);
                self.line(vec2(left, -4.5), vec2(left + 1., top), 0.95);
                self.line(vec2(left + 1., top), vec2(0., top), 0.95);
                self.line(vec2(left, 6.75), vec2(right, 6.75), 0.95);
                self.line(vec2(right, 6.75), vec2(right, -2.), 0.95);
                let at = vec2(right, top);
                match symbol {
                    New => self.plus(at, 3., 1.),
                    Disconnect => self.cross(at, 2., 1.),
                    _ => self.ring(at, 2.5, 1.),
                }
            }
            FolderArrow => {
                self.stroke(&[
                    vec2(-7.25, 5.75),
                    vec2(-7.25, -5.75),
                    vec2(-6., -7.25),
                    vec2(-2., -7.25),
                    vec2(-1., -6.25),
                    vec2(-0.5, -4.75),
                    vec2(6.5, -4.75),
                    vec2(7.25, -4.),
                    vec2(7.25, 5.75),
                    vec2(6., 7.),
                    vec2(-6., 7.),
                    vec2(-7.25, 5.75),
                ]);
                self.line(vec2(-3., 1.), vec2(3., 1.), 1.);
                self.stroke(&[vec2(-0.5, -2.5), vec2(3., 1.), vec2(-0.5, 4.5)]);
            }
            Pin | PinBase => {
                let base = symbol == PinBase;
                let anchor = vec2(0., if base { -3. } else { -2.25 });
                let radius = if base { 4.25 } else { 4.875 };
                self.ring(anchor, if base { 2. } else { 2.25 }, 1.);
                self.arc(anchor, radius, -7. * PI / 6. ..=PI / 6., 1.);
                let tip = vec2(0., if base { 5.5 } else { 7.25 });
                for sign in [-1., 1.] {
                    self.line(anchor + vec2(sign * 0.866, 0.5) * radius, tip, 1.);
                    if base {
                        self.line(vec2(2.25 * sign, 7.), vec2(5. * sign, 7.), 1.);
                        self.line(vec2(3.75 * sign, 3.), vec2(5. * sign, 3.), 1.);
                        let start = -sign * PI / 2.;
                        self.arc(vec2(5. * sign, 5.), 2., start..=start + PI, 1.);
                    }
                }
            }
            ClearPath => {
                self.stroke(&[
                    vec2(-6.5, 0.),
                    vec2(-2.5, -3.75),
                    vec2(6.5, -3.75),
                    vec2(6.5, 3.75),
                    vec2(-2.5, 3.75),
                    vec2(-6.5, 0.),
                ]);
                self.cross(vec2(1.75, 0.), 2., 1.);
            }
            Tray => {
                self.polygon(&[
                    vec2(-7.5, -7.5),
                    vec2(7.5, -7.5),
                    vec2(7.5, 7.5),
                    vec2(-7.5, 7.5),
                    vec2(5., 5.),
                    vec2(5., -5.),
                ]);
                self.polygon(&[
                    vec2(-5., -5.),
                    vec2(2.5, -3.7),
                    vec2(2.5, 3.7),
                    vec2(-5., 5.),
                ]);
            }
        }
    }
}

fn image(symbol: Symbol, side: usize) -> egui::ColorImage {
    let mut pen = Pen {
        scale: side as f32 / 24.,
        raster: Rasterizer::new(side, side),
    };
    pen.draw(symbol);
    super::mask(pen.raster, side)
}

pub(in crate::ui) fn draw(ui: &Ui, at: Pos2, symbol: Symbol, ink: Color32) {
    let scale = ui.ctx().pixels_per_point();
    let center = (at * scale).round() / scale;
    let side = (24. * scale).round().clamp(12., 120.) as usize;
    let key = egui::Id::new(("symbol", symbol, side));
    super::show(ui, center - vec2(12., 12.), key, ink, || {
        image(symbol, side)
    });
}

#[test]
fn symbols_fit_their_canvas_and_have_visible_strokes() {
    use Symbol::*;
    for icon in [
        Square,
        Circle,
        Pinwheel,
        Star,
        Marker,
        Plane,
        Bookmark,
        Wifi,
        Heart,
        Settings,
        Close,
        CloseTab,
        Menu,
        Plus,
        Find,
        Layout,
        Focus,
        Tunnels,
        Dots,
        Info,
        Chevron,
        Up,
        Reload,
        Sync,
        Command,
        New,
        Disconnect,
        Connect,
        Tray,
        FolderArrow,
        Pin,
        PinBase,
        ClearPath,
    ] {
        for size in [24, 48] {
            let pixels = image(icon, size);
            assert!(pixels.pixels.iter().any(|v| v.a() > 130));
            assert!(pixels.pixels[..size].iter().all(|v| v.a() == 0));
            assert!(
                pixels.pixels[(size - 1) * size..]
                    .iter()
                    .all(|v| v.a() == 0)
            );
        }
    }
}
