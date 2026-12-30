//! Symbols use one 24-point canvas. Small native strikes retain thin strokes
//! at 1x and 2x. Other scales are rasterized directly from the outlines.
use super::*;
use crate::ui::theme::{Palette, attenuate};
use egui::Vec2;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::ui) enum Symbol {
    Settings,
    ResetLabel,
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
    Expand,
    Restore,
    OpenSession,
    Left,
    Reload,
    Sync,
    Command,
    New,
    Disconnect,
    Connect,
    DisconnectDim,
    ConnectDim,
    Logo,
    FolderArrow,
    Pin,
    PinBase,
    Pushpin,
    Overflow,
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
            Square => self.polygon(&[
                vec2(-4., -4.),
                vec2(4.034, -4.),
                vec2(4.034, 4.034),
                vec2(-4., 4.034),
            ]),
            Circle => self.dot(vec2(0.12, 0.135), 4.445),
            Pinwheel => {
                for n in 0..4 {
                    let d = Vec2::angled(n as f32 * PI / 2.);
                    let at = |x, y| {
                        let v: Vec2 = d * x + d.rot90() * y;
                        point((12.1 + v.x) * self.scale, (12.1 + v.y) * self.scale)
                    };
                    self.raster.draw_cubic(
                        at(0., 0.),
                        at(-0.38, 2.73),
                        at(5.24, 2.73),
                        at(5.1, 0.),
                    );
                    self.raster.draw_line(at(5.1, 0.), at(0., 0.));
                }
            }
            Star => {
                let mut star = [origin; 10];
                for (i, point) in star.iter_mut().enumerate() {
                    let angle = -PI / 2. + i as f32 * PI / 5.;
                    *point = vec2(0.125, 0.66)
                        + Vec2::angled(angle) * if i % 2 == 0 { 5.36 } else { 2.05 };
                }
                self.polygon(&star);
            }
            Marker | Heart => {
                // Both contours have two mirrored halves with a shared lower point.
                let heart = symbol == Heart;
                let (top, shoulder, control, side, tip) = if heart {
                    (-2.91, (0.78, -5.47), (4.75, -5.), (4.75, -2.08), 4.87)
                } else {
                    (-4.8, (1.99, -4.8), (3.06, -3.38), (3.06, -1.5), 5.2)
                };
                for sign in [-1., 1.] {
                    let at = |(x, y): (f32, f32)| {
                        point((12.12 + sign * x) * self.scale, (12. + y) * self.scale)
                    };
                    let mut cap = [at((0., top)), at(shoulder), at(control), at(side)];
                    let mut edge = [at(side), at((3.06, 0.15)), at((0.88, 1.63)), at((0., tip))];
                    if sign < 0. {
                        cap.reverse();
                        edge.reverse();
                    }
                    self.raster.draw_cubic(cap[0], cap[1], cap[2], cap[3]);
                    if heart {
                        self.raster.draw_quad(edge[0], at((4.75, 0.425)), edge[3]);
                    } else {
                        self.raster.draw_cubic(edge[0], edge[1], edge[2], edge[3]);
                    }
                }
            }
            Plane => self.polygon(&[
                vec2(-4.73, -0.44),
                vec2(4.9, -4.66),
                vec2(0.65, 5.13),
                vec2(-0.23, 0.61),
            ]),
            Bookmark => self.polygon(&[
                vec2(-2.5, 5.),
                vec2(-2.5, -2.23),
                vec2(0.23, -4.65),
                vec2(2.525, -2.23),
                vec2(2.525, 5.),
                vec2(0.23, 2.51),
            ]),
            Wifi => {
                let at = vec2(0.1, 3.69);
                for radius in [3.91, 6.47] {
                    self.arc(at, radius, -0.755 * PI..=-0.245 * PI, 1.5);
                }
                self.arc(vec2(0.1, 3.82), 1.11, -0.75 * PI..=-0.25 * PI, 2.22);
            }
            Settings => {
                self.ring(mid, 3., 1.);
                for n in 0..8 {
                    let d = Vec2::angled(n as f32 * PI / 4.);
                    self.line(mid + 3.4 * d, mid + 4.96 * d, 1.);
                }
            }
            ResetLabel => {
                self.frame(origin, 3.875, 3.875, 1.);
                self.line(vec2(-3.75, 3.75), vec2(3.75, -3.75), 1.);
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
            Chevron | Expand | Restore => {
                let direction = if symbol == Expand { -1. } else { 1. };
                for sign in [-1., 1.] {
                    self.line(
                        vec2(4. * sign, -1.75 * direction),
                        vec2(-0.15 * sign, 2.25 * direction),
                        1.,
                    );
                }
            }
            OpenSession => self.stroke(&[vec2(-4., -7.), vec2(3., 0.), vec2(-4., 7.)]),
            Overflow => {
                for x in [-4.5, 0.] {
                    self.stroke(&[vec2(x, -2.75), vec2(x + 2.5, 0.), vec2(x, 2.75)]);
                }
            }
            Left => {
                self.line(vec2(-7., 0.25), vec2(7.25, 0.25), 1.);
                for sign in [-1., 1.] {
                    self.line(
                        vec2(-3., 0.25 + 4.25 * sign),
                        vec2(-7.5, 0.25 - 0.18 * sign),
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
                let mid = vec2(0.22, 0.14);
                let arm = 2.96;
                let radius = 1.645;
                let width = 1.29;
                for sign in [-1., 1.] {
                    let cross = sign * (arm - radius);
                    self.line(mid + vec2(-arm, cross), mid + vec2(arm, cross), width);
                    self.line(mid + vec2(cross, -arm), mid + vec2(cross, arm), width);
                }
                for i in 0..4 {
                    let start = PI / 2. * i as f32;
                    let center =
                        mid + Vec2::angled(start + PI / 4.) * arm * std::f32::consts::SQRT_2;
                    self.arc(center, radius, start + PI * 1.5..=start + PI * 3., width);
                }
            }
            New | Disconnect | DisconnectDim | Connect | ConnectDim => {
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
                    Disconnect | DisconnectDim => self.cross(at, 2., 1.),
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
            Pushpin => {
                // The half-point offset keeps the strokes sharp at 1x.
                let at = |x: f32, y: f32| vec2(x - 0.5, y);
                self.line(at(-4.5, -6.5), at(4.5, -6.5), 1.);
                for sign in [-1., 1.] {
                    self.stroke(&[at(3. * sign, -6.), at(3. * sign, -1.), at(5. * sign, 1.5)]);
                }
                self.line(at(-5.5, 1.5), at(5.5, 1.5), 1.);
                self.line(at(0., 2.), at(0., 7.), 1.);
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
            Logo => {
                self.polygon(&[
                    vec2(-7.5, -7.5),
                    vec2(7.5, -7.5),
                    vec2(7.5, 7.5),
                    vec2(-7.5, 7.5),
                    vec2(5., 5.),
                    vec2(5., -5.),
                ]);
                self.polygon(&[
                    vec2(-5.15, -5.05),
                    vec2(3.2, -4.),
                    vec2(3.2, 4.),
                    vec2(-5.15, 5.1),
                ]);
                // The opposite winding cuts the plus out of the door.
                let (at, arm, half) = (vec2(-1., 0.), 2.5, 1.);
                self.polygon(
                    &[
                        (-half, -arm),
                        (-half, -half),
                        (-arm, -half),
                        (-arm, half),
                        (-half, half),
                        (-half, arm),
                        (half, arm),
                        (half, half),
                        (arm, half),
                        (arm, -half),
                        (half, -half),
                        (half, -arm),
                    ]
                    .map(|(x, y)| at + vec2(x, y)),
                );
            }
        }
    }
}

// The two strikes store ten glyphs in SHAPES order, then row-major
// pixels. Each sample is a pair of A8 coverages (fill, stroke). The
// smaller strike needs more samples per pixel to retain fine edges.
fn marker(symbol: Symbol, side: usize, ink: Color32) -> Option<egui::ColorImage> {
    const SMALL: &[u8; 10 * 12 * 12 * 32] = include_bytes!("../../../assets/icons/markers-12.a8");
    const RETINA: &[u8; 10 * 24 * 24 * 16] = include_bytes!("../../../assets/icons/markers-24.a8");
    let index = super::session::SHAPES.iter().position(|m| m.0 == symbol)?;
    let (atlas, stride): (&[u8], usize) = match side {
        24 => (SMALL, 32),
        48 => (RETINA, 16),
        _ => return None,
    };
    let width = side / 2;
    let mut result = egui::ColorImage::filled([side, side], Color32::TRANSPARENT);
    let glyph = atlas.chunks_exact(width * width * stride).nth(index)?;
    for (i, samples) in glyph.chunks_exact(stride).enumerate() {
        let mut sum = [0_u16; 4];
        for &[fill, edge] in samples.as_chunks::<2>().0 {
            for (v, c) in sum.iter_mut().zip(ink.to_array()) {
                let under = attenuate(attenuate(c, fill), 255 - edge);
                *v += u16::from(attenuate(c, edge)) + u16::from(under);
            }
        }
        let [r, g, b, a] = sum.map(|v| (v / (stride / 2) as u16) as u8);
        let pos = (side / 4 + i % width, side / 4 + i / width);
        result[pos] = Color32::from_rgba_premultiplied(r, g, b, a);
    }
    Some(result)
}

/// The original rasterizes an icon for the first screen that shows it. One
/// drawn at 2x keeps a reduced strike when its window moves to a 1x screen.
/// One first drawn at 1x has its own strike with slightly different edges.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Origin {
    Native,
    Retina,
}

impl Origin {
    // The original loads these standard actions with the application
    // toolbar even if a panel or a menu still hides their buttons.
    fn tool(ui: &Ui, symbol: Symbol, side: usize) -> Self {
        use Symbol::*;
        match symbol {
            Find | ClearPath | FolderArrow | Pin | PinBase | Restore | ResetLabel => {
                Self::standard(ui, side)
            }
            _ => Self::of(ui, symbol, side),
        }
    }

    fn standard(ui: &Ui, side: usize) -> Self {
        Self::of(ui, "standard-actions", side)
    }

    /// Record that `icon` is drawn on a canvas of `side` device pixels.
    pub(super) fn of(ui: &Ui, icon: impl std::hash::Hash, side: usize) -> Self {
        let id = egui::Id::new(("icon-origin", icon, ui.visuals().dark_mode));
        ui.data_mut(|data| {
            let seen = data.get_temp_mut_or_default::<bool>(id);
            *seen |= side == 48;
            if *seen { Self::Retina } else { Self::Native }
        })
    }
}

fn tool_mask(
    symbol: Symbol,
    side: usize,
    ink: Color32,
    dark: bool,
    origin: Origin,
) -> Option<egui::ColorImage> {
    use Symbol::*;
    // Each glyph stores a pair of A8 planes interleaved per pixel. The
    // native themes have different pen weights and disabled opacities.
    const TOOLS: [Symbol; 29] = [
        Find,
        Tunnels,
        Focus,
        Layout,
        Settings,
        Close,
        Plus,
        Menu,
        New,
        DisconnectDim,
        ConnectDim,
        Info,
        Reload,
        Chevron,
        Dots,
        Disconnect,
        Connect,
        CloseTab,
        ResetLabel,
        Left,
        Sync,
        ClearPath,
        FolderArrow,
        Pin,
        PinBase,
        Expand,
        Restore,
        OpenSession,
        Overflow,
    ];
    // On the 1x grid the plus, refresh arrows and connection rings
    // project one extra row above the 16-point glyph box.
    const STRIKE: usize = TOOLS.len() * 16 * 17 * 2;
    const SMALL: &[u8; 2 * STRIKE] = include_bytes!("../../../assets/icons/tools-16.a8");
    const RETINA: &[u8; TOOLS.len() * 32 * 32 * 2] =
        include_bytes!("../../../assets/icons/tools-32.a8");
    let atlas: &[u8] = match side {
        24 if origin == Origin::Retina => &SMALL[..STRIKE],
        24 => &SMALL[STRIKE..],
        48 => RETINA,
        _ => return None,
    };
    let index = TOOLS.iter().position(|&s| s == symbol)?;
    let width = side * 2 / 3;
    let overshoot = usize::from(side == 24);
    let glyph = atlas
        .chunks_exact(2 * width * (width + overshoot))
        .nth(index)?;
    let mut image = egui::ColorImage::filled([side, side], Color32::TRANSPARENT);
    for (i, mask) in glyph.as_chunks::<2>().0.iter().enumerate() {
        let x = side / 6 + i % width;
        let y = side / 6 - overshoot + i / width;
        image[(x, y)] = ink.gamma_multiply_u8(mask[usize::from(!dark)]);
    }
    Some(image)
}

pub(in crate::ui) fn grip(ui: &Ui, top_left: Pos2) {
    let dark = ui.visuals().dark_mode;
    let rect = Rect::from_min_size(top_left, vec2(5., 17.));
    super::bitmap(ui, rect, egui::Id::new(("toolbar-grip", dark)), || {
        let (shade, light) = if dark { (83, 108) } else { (186, 243) };
        let mut image = egui::ColorImage::filled([5, 17], Color32::TRANSPARENT);
        for y in 0..17 {
            for x in 0..5 {
                let tone = match (x % 3, y % 3) {
                    (2, _) | (_, 2) => continue,
                    (0, 0) => shade,
                    _ => light,
                };
                image[(x, y)] = Color32::from_gray(tone);
            }
        }
        image
    });
}

fn image(
    symbol: Symbol,
    side: usize,
    ink: Color32,
    dark: bool,
    origin: Origin,
) -> egui::ColorImage {
    if let Some(image) = tool_mask(symbol, side, ink, dark, origin) {
        return image;
    }
    if let Some(image) = marker(symbol, side, ink) {
        return image;
    }
    let mut pen = Pen {
        scale: side as f32 / 24.,
        raster: Rasterizer::new(side, side),
    };
    pen.draw(symbol);
    super::tint(super::mask(pen.raster, side), ink)
}

fn sign_image(
    side: usize,
    dark: bool,
    add: bool,
    populated: bool,
    origin: Origin,
) -> egui::ColorImage {
    let disabled = !add && !populated;
    let ink = if disabled {
        Color32::from_gray(if dark { 152 } else { 93 })
    } else {
        Palette::new(dark).tool_ink()
    };
    let native = side == 24 && (origin == Origin::Native || (populated && !dark));
    // The disabled variant uses the untinted mask in either theme.
    let mut sign = if native {
        native_sign(ink, add)
    } else {
        image(Symbol::Plus, side, ink, dark && !disabled, Origin::Retina)
    };
    if !add {
        if !native {
            // Continue the horizontal stroke through the intersection.
            let mid = side / 2;
            for y in 0..side {
                for x in [mid - 1, mid] {
                    sign[(x, y)] = sign[(mid - 2, y)];
                }
            }
        }
        if dark && disabled {
            if native {
                // The disabled leading cap has exactly half coverage.
                for y in [10, 11] {
                    sign[(4, y)] = ink.gamma_multiply_u8(128);
                }
            }
            // The disabled dark icon truncates its premultiplied channel.
            for pixel in &mut sign.pixels {
                let a = pixel.a();
                let v = (u16::from(ink.r()) * u16::from(a) / 255) as u8;
                *pixel = Color32::from_rgba_premultiplied(v, v, v, a);
            }
        }
    }
    sign
}

/// The strike of a sign first drawn at 1x fills the 16-pixel icon box.
fn native_sign(ink: Color32, add: bool) -> egui::ColorImage {
    let mut sign = egui::ColorImage::filled([24, 24], Color32::TRANSPARENT);
    for i in 4..20 {
        let along = |near, far| match i {
            4 => near,
            19 => far,
            11 | 12 if add => 254,
            _ => 252,
        };
        for mid in [11, 12] {
            if add {
                sign[(mid, i - 1)] = ink.gamma_multiply_u8(along(146, 126));
            }
            sign[(i, mid - 1)] = ink.gamma_multiply_u8(along(126, 146));
        }
    }
    sign
}

pub(in crate::ui) fn table_sign(ui: &Ui, at: Pos2, add: bool, populated: bool) {
    let scale = ui.ctx().pixels_per_point();
    let side = if scale <= 1. { 24 } else { 48 };
    let dark = ui.visuals().dark_mode;
    let origin = Origin::standard(ui, side);
    let id = egui::Id::new(("table-sign", add, side, populated, dark, origin));
    let center = (at * scale).round() / scale;
    super::bitmap(
        ui,
        Rect::from_center_size(center, vec2(24., 24.)),
        id,
        || sign_image(side, dark, add, populated, origin),
    );
}

pub(in crate::ui) fn draw(ui: &Ui, at: Pos2, symbol: Symbol, ink: Color32) {
    let scale = ui.ctx().pixels_per_point();
    let center = (at * scale).round() / scale;
    let side = (24. * scale).round().clamp(12., 120.) as usize;
    let dark = ui.visuals().dark_mode;
    let origin = Origin::tool(ui, symbol, side);
    let key = egui::Id::new(("symbol", symbol, side, ink, dark, origin));
    super::bitmap(
        ui,
        Rect::from_center_size(center, vec2(24., 24.)),
        key,
        || image(symbol, side, ink, dark, origin),
    );
}

#[test]
fn disabled_table_minus_keeps_a_single_horizontal_stroke_at_both_scales() {
    for (side, dark, start, end, edge, center) in [
        (24, true, 8, 15, 76, 89),
        (24, false, 8, 15, 192, 175),
        (48, true, 17, 31, 150, 150),
        (48, false, 17, 31, 96, 96),
    ] {
        let minus = sign_image(side, dark, false, false, Origin::Retina);
        let bg = Color32::from_gray(if dark { 28 } else { 255 });
        let row = side / 2 - 2;
        let tone = |x| bg.blend(minus[(x, row)]).r();
        assert_eq!(tone(side / 2), center, "side {side}, dark {dark}");
        assert_eq!(tone(end), edge);
        assert_ne!(tone(start), bg.r());
        assert_eq!(minus[(side / 2, row - 1)], Color32::TRANSPARENT);
    }
}

#[test]
fn session_field_icons_keep_their_diagonal_and_fine_strokes() {
    let small = image(
        Symbol::ResetLabel,
        24,
        Color32::BLACK,
        false,
        Origin::Retina,
    );
    assert_eq!(small[(7, 7)].a(), 33);
    assert_eq!(small[(12, 12)].a(), 62);
    let large = image(Symbol::ResetLabel, 48, Color32::WHITE, true, Origin::Retina);
    assert_eq!(large[(24, 24)].a(), 255);
    let gear = image(Symbol::Settings, 48, Color32::BLACK, false, Origin::Retina);
    assert_eq!(gear[(24, 24)].a(), 0);
    assert!(gear.pixels.iter().any(|p| (1..255).contains(&p.a())));
}

#[test]
fn small_toolbar_strokes_retain_fractional_coverage() {
    let find = image(Symbol::Find, 48, Color32::WHITE, true, Origin::Retina);
    assert_eq!(find[(27, 21)].a(), 65);
    let gear = image(Symbol::Settings, 48, Color32::WHITE, true, Origin::Retina);
    assert_eq!(gear[(30, 19)].a(), 81);
    let compact = image(Symbol::Settings, 24, Color32::WHITE, true, Origin::Retina);
    assert_eq!(compact[(12, 8)].a(), 165);
}

#[test]
fn filer_controls_keep_their_native_stroke_bounds() {
    for (symbol, size, bounds) in [
        (Symbol::Left, 24, [4, 7, 20, 17]),
        (Symbol::Sync, 24, [6, 3, 20, 20]),
        (Symbol::ClearPath, 24, [5, 6, 19, 16]),
        (Symbol::FolderArrow, 48, [8, 9, 40, 40]),
        (Symbol::Pin, 48, [14, 9, 35, 40]),
        (Symbol::PinBase, 48, [9, 9, 39, 40]),
        (Symbol::Overflow, 24, [7, 9, 16, 15]),
        (Symbol::Overflow, 48, [15, 18, 32, 30]),
    ] {
        for dark in [false, true] {
            let icon = image(symbol, size, Color32::WHITE, dark, Origin::Retina);
            let mut actual = [size, size, 0, 0];
            for (i, pixel) in icon.pixels.iter().enumerate() {
                if pixel.a() != 0 {
                    let (x, y) = (i % size, i / size);
                    actual[0] = actual[0].min(x);
                    actual[1] = actual[1].min(y);
                    actual[2] = actual[2].max(x + 1);
                    actual[3] = actual[3].max(y + 1);
                }
            }
            assert_eq!(actual, bounds, "dark={dark}, {size}px");
        }
    }
}

#[test]
fn toolbar_strike_keeps_the_overshoot_above_the_one_x_glyph_box() {
    let panel = Color32::from_gray(236);
    for (symbol, x, value) in [
        (Symbol::New, 15, 155),
        (Symbol::ConnectDim, 16, 162),
        (Symbol::Connect, 16, 115),
    ] {
        let image = tool_mask(symbol, 24, Color32::BLACK, false, Origin::Retina).unwrap();
        assert_eq!(panel.blend(image[(x, 3)]).r(), value);
    }
}

#[test]
fn marker_edges_are_fitted_to_each_native_scale() {
    let square = image(Symbol::Square, 24, Color32::WHITE, true, Origin::Retina);
    assert_eq!(square[(7, 10)].a(), 4);
    assert_eq!(square[(8, 10)].a(), 255);
    let circle = image(Symbol::Circle, 48, Color32::WHITE, true, Origin::Retina);
    assert_eq!(circle[(22, 15)].a(), 86);
    assert_eq!(circle[(24, 15)].a(), 171);
    assert_eq!(circle[(24, 24)].a(), 255);
    assert_eq!(circle[(15, 15)].a(), 0);
    let rose = image(
        Symbol::Circle,
        48,
        Color32::from_rgb(188, 143, 143),
        true,
        Origin::Retina,
    );
    assert_eq!(rose[(27, 16)].to_array(), [187, 143, 143, 255]);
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
        ResetLabel,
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
        Expand,
        Restore,
        OpenSession,
        Left,
        Reload,
        Sync,
        Command,
        New,
        Disconnect,
        DisconnectDim,
        Connect,
        ConnectDim,
        Logo,
        FolderArrow,
        Pin,
        PinBase,
        Pushpin,
        Overflow,
        ClearPath,
    ] {
        for size in [24, 36, 48, 72] {
            let pixels = image(icon, size, Color32::WHITE, true, Origin::Retina);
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

#[test]
fn tools_first_drawn_at_one_x_keep_their_own_strike() {
    // Canvas positions of the folder pixels that differ between the strikes.
    let tone = |origin, dark, at| {
        let (ink, panel) = if dark { (161, 28) } else { (0, 236) };
        let icon = image(
            Symbol::FolderArrow,
            24,
            Color32::from_gray(ink),
            dark,
            origin,
        );
        Color32::from_gray(panel).blend(icon[at]).r()
    };
    let differing = |dark| {
        let at = |i| (i % 24, i / 24);
        (0..24_usize * 24)
            .filter(|&i| tone(Origin::Native, dark, at(i)) != tone(Origin::Retina, dark, at(i)))
            .count()
    };
    assert_eq!((differing(true), differing(false)), (7, 19));

    egui::__run_test_ui(|ui| {
        for (symbol, side, expected) in [
            (Symbol::New, 24, Origin::Native),
            (Symbol::New, 48, Origin::Retina),
            (Symbol::New, 24, Origin::Retina),
            (Symbol::Sync, 24, Origin::Native),
        ] {
            assert!(Origin::of(ui, symbol, side) == expected);
        }
    });
}

#[test]
fn both_one_x_strikes_cover_the_same_pixels() {
    use Symbol::*;
    let bounds = |symbol, dark, origin| {
        let icon = image(symbol, 24, Color32::WHITE, dark, origin);
        let mut area = [24, 24, 0, 0];
        for (i, _) in icon.pixels.iter().enumerate().filter(|(_, p)| p.a() > 16) {
            let (x, y) = (i % 24, i / 24);
            area = [
                area[0].min(x),
                area[1].min(y),
                area[2].max(x),
                area[3].max(y),
            ];
        }
        area
    };
    for symbol in [
        Find,
        Tunnels,
        Focus,
        Layout,
        Settings,
        Close,
        Plus,
        Menu,
        New,
        DisconnectDim,
        ConnectDim,
        Info,
        Reload,
        Chevron,
        Dots,
        Disconnect,
        Connect,
        CloseTab,
        ResetLabel,
        Left,
        Sync,
        ClearPath,
        FolderArrow,
        Pin,
        PinBase,
        Expand,
        Restore,
        OpenSession,
        Overflow,
    ] {
        for dark in [false, true] {
            let [native, reduced] =
                [Origin::Native, Origin::Retina].map(|origin| bounds(symbol, dark, origin));
            let shift = native.iter().zip(reduced).map(|(a, b)| a.abs_diff(b)).max();
            assert!(shift <= Some(1), "{native:?} {reduced:?}");
        }
    }
}

#[test]
fn logo_has_a_plus_cut_out_of_the_door() {
    let pixels = image(Symbol::Logo, 48, Color32::WHITE, true, Origin::Retina);
    let alpha = |x: f32, y: f32| pixels[((24. + 2. * x) as usize, (24. + 2. * y) as usize)].a();
    for (x, y) in [(-1., 0.), (-1., -2.), (-1., 1.5), (-3., 0.), (1., 0.)] {
        assert_eq!(alpha(x, y), 0);
    }
    for (x, y) in [(-3., -2.5), (1., -2.5), (-3., 2.), (1., 2.), (6., 0.)] {
        assert_eq!(alpha(x, y), 255);
    }
}

#[test]
fn a_table_sign_first_drawn_at_one_x_fills_its_box() {
    let row = |add, populated, dark: bool| {
        let panel = Color32::from_gray(if dark { 28 } else { 255 });
        let sign = sign_image(24, dark, add, populated, Origin::Native);
        (3..21)
            .map(|x| panel.blend(sign[(x, 11)]).r())
            .collect::<Vec<_>>()
    };
    let expected = |edge, near, mid, cross, far| {
        let mut row = vec![mid; 18];
        (row[0], row[17], row[1], row[16]) = (edge, edge, near, far);
        (row[8], row[9]) = (cross, cross);
        row
    };
    assert_eq!(row(true, false, true), expected(28, 94, 159, 160, 104));
    assert_eq!(row(false, false, true), expected(28, 90, 150, 150, 99));
    assert_eq!(row(true, true, false), expected(255, 129, 3, 1, 109));
    assert_eq!(row(false, false, false), expected(255, 175, 95, 95, 162));
    let plus = sign_image(24, true, true, false, Origin::Native);
    let column: Vec<_> = (0..24).filter(|&y| plus[(11, y)].a() > 0).collect();
    assert_eq!(column, (3..19).collect::<Vec<_>>());
}

#[test]
fn file_tools_keep_the_shared_strike_after_moving_to_standard_density() {
    use Symbol::*;
    egui::__run_test_ui(|ui| {
        // The toolbar is present immediately. The other controls may be
        // hidden until after the viewport has changed display.
        let _ = Origin::tool(ui, Find, 48);
        for (symbol, dark_sample, light_sample) in [
            (ClearPath, (6, 10, 141), (12, 8, 226)),
            (FolderArrow, (5, 4, 103), (4, 7, 2)),
            (Pin, (8, 5, 69), (12, 4, 90)),
            (PinBase, (13, 4, 80), (11, 5, 145)),
            (Restore, (7, 10, 31), (8, 11, 197)),
        ] {
            for (dark, (x, y, expected)) in [(true, dark_sample), (false, light_sample)] {
                let panel = Color32::from_gray(if dark { 28 } else { 236 });
                let glyph = image(
                    symbol,
                    24,
                    Palette::new(dark).tool_ink(),
                    dark,
                    Origin::tool(ui, symbol, 24),
                );
                assert_eq!(
                    panel.blend(glyph[(x, y)]).r(),
                    expected,
                    "{symbol:?} in dark mode {dark}"
                );
            }
        }
    });
}

#[test]
fn populated_light_table_keeps_the_full_sign_after_a_display_change() {
    for add in [true, false] {
        let glyph = sign_image(24, false, add, true, Origin::Retina);
        assert_eq!(
            glyph.pixels,
            sign_image(24, false, add, true, Origin::Native).pixels
        );
    }
}

#[test]
fn table_signs_share_the_toolbar_cache_before_the_dialog_is_opened() {
    egui::__run_test_ui(|ui| {
        assert!(Origin::standard(ui, 24) == Origin::Native);
        let _ = Origin::tool(ui, Symbol::Find, 48);
        assert!(Origin::standard(ui, 24) == Origin::Retina);
    });
}
