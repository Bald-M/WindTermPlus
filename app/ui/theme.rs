use crate::settings::{TerminalFont, Theme};
use alacritty_terminal::{
    term::color::Colors,
    vte::ansi::{Color, Rgb},
};
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

/// The bundled Roboto Mono face has two slightly wider ASCII glyphs.
/// Quantize each advance to the 26.6 layout grid before positioning a run.
pub(super) const fn glyph_advance(ch: char, size: f32) -> f32 {
    let units = if matches!(ch, '-' | 'f') {
        1230.
    } else {
        1229.
    };
    advance(units, size)
}

pub(super) const fn advance(units: f32, size: f32) -> f32 {
    (size * units * 64. / 2048.) as u32 as f32 / 64.
}

/// The original face spans 2701 of 2048 units from ascent to descent.
#[cfg(target_os = "macos")]
pub(super) fn line_height(size: f32) -> f32 {
    (size * 2701. / 2048.).ceil()
}

pub(super) const UI_ADVANCE: f32 = glyph_advance('M', 12.);

pub(super) fn ui_width(label: &str) -> f32 {
    label.chars().map(|ch| glyph_advance(ch, 12.)).sum()
}

pub(super) const ONE_KEY_INK: Color32 = hex(0xff8c00);

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Qt's eight-bit coverage multiplication. Its two shifts round a few
/// products differently from the GPU blend unit's division by 255.
pub(super) fn attenuate(value: u8, coverage: u8) -> u8 {
    let product = u32::from(value) * u32::from(coverage);
    ((product + (product >> 8) + 128) >> 8) as u8
}

/// Extra brightness contributed by an 8-bit GPU blend over a gray surface.
#[cfg(target_os = "macos")]
pub(super) fn blend_excess(bg: Color32, alpha: u8) -> u8 {
    let uncovered = 255 - alpha;
    let gpu = bg.gamma_multiply_u8(uncovered).r();
    gpu.saturating_sub(attenuate(bg.r(), uncovered))
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
    pub foreground: Color32,
    pub field: Color32,
    pub caret_line: Color32,
    pub caret_margin: Color32,
    pub inactive_tab: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selected: Color32,
    pub danger: Color32,
    pub amber: Color32,
}

impl Palette {
    pub(super) fn terminal(self, theme: Theme) -> Self {
        if theme == Theme::BlackAndWhite {
            Self {
                canvas: hex(0x272822),
                ..Self::new(true)
            }
        } else {
            self
        }
    }

    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                canvas: hex(0x1c1c1c),
                foreground: hex(0xf8f8f2),
                field: hex(0x333333),
                caret_line: hex(0x31313b),
                caret_margin: hex(0x282832),
                inactive_tab: hex(0x333333),
                panel: hex(0x1c1c1c),
                raised: hex(0x1c1c1c),
                line: hex(0x444444),
                hover: hex(0x333333),
                text: hex(0xbbbbbb),
                muted: hex(0xa1a1a1),
                accent: hex(0x007acc),
                on_accent: Color32::WHITE,
                selected: hex(0x282828),
                danger: hex(0xff398d),
                amber: hex(0xffa500),
            }
        } else {
            Self {
                dark,
                canvas: Color32::WHITE,
                foreground: hex(0x333333),
                field: Color32::WHITE,
                caret_line: hex(0xe1ebeb),
                caret_margin: hex(0xefeff9),
                inactive_tab: hex(0xdfdfdf),
                panel: hex(0xececec),
                raised: hex(0xececec),
                line: hex(0xc0c0c0),
                hover: hex(0xd9d9d9),
                text: hex(0x333333),
                muted: hex(0x303030),
                accent: hex(0x007acc),
                on_accent: Color32::WHITE,
                selected: hex(0xdfdfdf),
                danger: hex(0xb3004f),
                amber: hex(0x996000),
            }
        }
    }

    /// The border of a focused field.
    pub fn focus(self) -> Color32 {
        if self.dark {
            self.accent
        } else {
            hex(0x1e90ff)
        }
    }

    pub fn tool_ink(self) -> Color32 {
        if self.dark {
            self.muted
        } else {
            Color32::BLACK
        }
    }

    pub fn tab(self) -> Color32 {
        if self.dark { self.panel } else { hex(0xf5f5f5) }
    }

    pub fn tree_ink(self) -> Color32 {
        if self.dark { self.text } else { hex(0x444444) }
    }

    /// The name of a session that has ended or has news, if either.
    pub fn alert(self, pane: &crate::workspace::Pane) -> Option<Color32> {
        if !pane.live() {
            Some(hex(0xff0000))
        } else {
            pane.unread.then(|| hex(0x1e90ff))
        }
    }

    pub fn focused_selection(self) -> Color32 {
        if self.dark {
            self.inactive_tab
        } else {
            self.line
        }
    }

    pub fn ansi(self, index: usize) -> Color32 {
        let base = if self.dark {
            [
                0x333333, 0xc4265e, 0x86b42b, 0xd0a500, 0x3465a4, 0x8c6bc8, 0x56adbc, 0xe3e3dd,
                0x666666, 0xf92672, 0xa6e22e, 0x9e862f, 0x819aff, 0xae81ff, 0x66d9ef, 0xf8f8f2,
            ]
        } else {
            [
                0x272822, 0xdc322f, 0x32cd32, 0xffd700, 0x3465a4, 0xd33682, 0x3a96dd, 0xd3d3d3,
                0x333333, 0xff7882, 0x3cb371, 0xd2691e, 0x80baff, 0xd778ff, 0x78ffff, 0x708090,
            ]
        };
        match index {
            0..=15 => hex(base[index]),
            16..=231 => {
                let n = index - 16;
                let channel = |v: usize| if v == 0 { 0 } else { 55 + 40 * v as u8 };
                Color32::from_rgb(channel(n / 36), channel(n / 6 % 6), channel(n % 6))
            }
            232..=255 => Color32::from_gray(8 + 10 * (index - 232) as u8),
            257 => self.canvas,
            258 => hex(0xffa500),
            259..=266 => hex(base[index - 259]).lerp_to_gamma(self.canvas, 0.35),
            267 if self.dark => Color32::WHITE,
            268 => self.muted,
            _ => self.foreground,
        }
    }

    pub fn resolve(self, color: Color, overrides: &Colors) -> Color32 {
        let rgb = |v: Rgb| Color32::from_rgb(v.r, v.g, v.b);
        let index = match color {
            Color::Spec(v) => return rgb(v),
            Color::Indexed(i) => i as usize,
            Color::Named(i) => i as usize,
        };
        overrides[index]
            .map(rgb)
            .unwrap_or_else(|| self.ansi(index))
    }

    pub fn rgb(self, index: usize) -> Rgb {
        let c = self.ansi(index);
        Rgb {
            r: c.r(),
            g: c.g(),
            b: c.b(),
        }
    }
}

pub fn apply(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(match theme {
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light | Theme::BlackAndWhite => egui::ThemePreference::Light,
        Theme::System => egui::ThemePreference::System,
    });
}

pub(super) const TERMINAL_FONTS: &[(TerminalFont, &str)] = &[
    (TerminalFont::RobotoMono, "Roboto Mono"),
    (TerminalFont::JetBrainsMono, "JetBrains Mono"),
    (TerminalFont::IbmPlexMono, "IBM Plex Mono"),
    (TerminalFont::SourceCodePro, "Source Code Pro"),
    (TerminalFont::SpaceMono, "Space Mono"),
];

impl TerminalFont {
    pub(super) fn family(self) -> FontFamily {
        FontFamily::Name(
            match self {
                Self::RobotoMono => "terminal",
                Self::JetBrainsMono => "JetBrains Mono",
                Self::IbmPlexMono => "IBM Plex Mono",
                Self::SourceCodePro => "Source Code Pro",
                Self::SpaceMono => "Space Mono",
            }
            .into(),
        )
    }

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::RobotoMono => include_bytes!("../../assets/fonts/RobotoMono-Terminal.ttf"),
            Self::JetBrainsMono => include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf"),
            Self::IbmPlexMono => include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf"),
            Self::SourceCodePro => include_bytes!("../../assets/fonts/SourceCodePro-Regular.ttf"),
            Self::SpaceMono => include_bytes!("../../assets/fonts/SpaceMono-Regular.ttf"),
        }
    }
}

/// The platform adapter for screen readers panics if the focus is on a widget
/// that is not in the window. A widget may get the focus one frame before it
/// appears, so report the window itself until then.
struct ReportedFocus;

impl egui::Plugin for ReportedFocus {
    fn debug_name(&self) -> &'static str {
        "Reported focus"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if let Some(update) = &mut output.platform_output.accesskit_update
            && !update.nodes.iter().any(|(id, _)| *id == update.focus)
            && let Some(tree) = &update.tree
        {
            update.focus = tree.root;
        }
    }
}

pub fn setup(ctx: &egui::Context, theme: Theme) {
    ctx.add_plugin(ReportedFocus);
    #[cfg(target_os = "macos")]
    ctx.add_plugin(super::core_text::NativeText::default());
    let mut fonts = FontDefinitions::default();
    // Resolve system fonts locally. No proprietary fonts are shipped with the app.
    let mut add = |path: &str, name: &str, families: &[FontFamily], first: bool| {
        if let Ok(bytes) = std::fs::read(path) {
            let mut font = FontData::from_owned(bytes);
            // Match Hiragino's baseline to Roboto Mono, including mixed CJK prompts.
            if path.ends_with("Hiragino Sans GB.ttc") {
                font.tweak.y_offset_factor = 0.27;
                font.tweak.scale = 0.96;
            }
            // Noto's collection starts with Japanese. Index 2 is Simplified Chinese.
            if path.contains("NotoSansCJK") {
                font.index = 2;
            }
            fonts.font_data.insert(name.into(), font.into());
            for family in families {
                let names = fonts.families.entry(family.clone()).or_default();
                if first {
                    names.insert(0, name.into());
                } else {
                    names.push(name.into());
                }
            }
        }
    };
    use FontFamily::{Monospace, Proportional};
    add(
        "/System/Library/Fonts/Menlo.ttc",
        "Menlo",
        &[Monospace],
        true,
    );
    for path in [
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simsun.ttc",
    ] {
        if std::path::Path::new(path).is_file() {
            add(path, "Chinese", &[Proportional, Monospace], false);
            break;
        }
    }
    add(
        "/System/Library/Fonts/Apple Symbols.ttf",
        "Symbols",
        &[Proportional, Monospace],
        false,
    );
    add(
        r"C:\Windows\Fonts\seguisym.ttf",
        "Symbols",
        &[Proportional, Monospace],
        false,
    );
    if fonts.font_data.contains_key("Menlo") {
        fonts
            .families
            .entry(Proportional)
            .or_default()
            .push("Menlo".into());
    }
    fonts.font_data.insert(
        "Roboto Mono".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/RobotoMono-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "Fira Code".into(),
        FontData::from_static(include_bytes!("../../assets/fonts/FiraCode-Symbols.ttf")).into(),
    );
    for family in [Monospace, Proportional] {
        let names = fonts.families.entry(family).or_default();
        names.splice(0..0, ["Roboto Mono".into(), "Fira Code".into()]);
    }
    let mut terminal = fonts.families[&Monospace].clone();
    terminal[0] = "Roboto Mono Terminal".into();
    for &(face, name) in TERMINAL_FONTS {
        let mut fallback = terminal.clone();
        if face != TerminalFont::RobotoMono {
            fallback.insert(0, name.into());
        }
        fonts.font_data.insert(
            fallback[0].clone(),
            FontData::from_static(face.bytes()).into(),
        );
        fonts.families.insert(face.family(), fallback);
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    for variant in [egui::Theme::Dark, egui::Theme::Light] {
        let p = Palette::new(variant == egui::Theme::Dark);
        ctx.style_mut_of(variant, |style| {
            for (key, size) in [
                (TextStyle::Body, 12.),
                (TextStyle::Button, 12.),
                (TextStyle::Small, 12.),
                (TextStyle::Heading, 14.),
            ] {
                style.text_styles.insert(key, FontId::proportional(size));
            }
            style.spacing.item_spacing = egui::vec2(6., 5.);
            style.spacing.button_padding = egui::vec2(6., 3.);
            style.spacing.interact_size.y = 23.;
            style.interaction.tooltip_delay = 0.45;
            let v = &mut style.visuals;
            v.panel_fill = p.panel;
            v.window_fill = p.raised;
            v.window_stroke = Stroke::new(1.0_f32, p.line);
            v.window_corner_radius = 4.into();
            v.menu_corner_radius = 2.into();
            v.window_shadow = egui::Shadow::NONE;
            v.extreme_bg_color = p.canvas;
            v.faint_bg_color = p.panel;
            v.selection.bg_fill = p.accent;
            v.selection.stroke = Stroke::new(1.0_f32, p.on_accent);
            v.hyperlink_color = p.accent;
            v.override_text_color = Some(p.text);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = 1.into();
                w.expansion = 0.;
                w.bg_stroke = Stroke::new(1.0_f32, p.line);
                w.fg_stroke = Stroke::new(1.4_f32, p.text);
            }
            v.widgets.inactive.weak_bg_fill = p.panel;
            v.widgets.inactive.bg_fill = p.hover;
            v.widgets.hovered.weak_bg_fill = p.hover;
            v.widgets.hovered.bg_fill = p.hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.muted);
            v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
            v.widgets.active.weak_bg_fill = p.selected;
            v.widgets.active.bg_fill = p.accent;
            v.text_cursor.stroke = Stroke::new(1.7_f32, p.accent);
        });
    }
    apply(ctx, theme);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_cube_gray_and_overrides_are_exact() {
        let p = Palette::new(true);
        assert_eq!(p.ansi(16), Color32::BLACK);
        assert_eq!(p.ansi(21), Color32::BLUE);
        assert_eq!(p.ansi(231), Color32::WHITE);
        assert_eq!(p.ansi(232), Color32::from_gray(8));
        assert_eq!(p.ansi(255), Color32::from_gray(238));
        let mut overrides = Colors::default();
        overrides[2] = Some(Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(
            p.resolve(Color::Indexed(2), &overrides),
            Color32::from_rgb(1, 2, 3)
        );
        assert_eq!(
            p.resolve(Color::Spec(Rgb { r: 5, g: 4, b: 9 }), &overrides),
            Color32::from_rgb(5, 4, 9)
        );
    }

    #[test]
    fn themes_distinguish_foreground_background_and_cursor() {
        let dark = Palette::new(true);
        let light = Palette::new(false);
        assert_ne!(dark.canvas, light.canvas);
        let mixed = light.terminal(Theme::BlackAndWhite);
        assert_eq!(mixed.ansi(257), hex(0x272822));
        assert_eq!(mixed.caret_line, dark.caret_line);
        assert_eq!(light.terminal(Theme::Light).canvas, light.canvas);
        for p in [light, dark] {
            assert_eq!(p.ansi(257), p.canvas);
            assert_eq!(p.ansi(256), p.foreground);
            assert_eq!(p.ansi(258), hex(0xffa500));
            assert_ne!(p.canvas, p.text);
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn small_differences_in_advance_can_move_the_next_glyph_across_a_pixel() {
    use egui::{Align2, RawInput, Shape, pos2};
    for scale in [1., 2.] {
        let ctx = egui::Context::default();
        setup(&ctx, Theme::Dark);
        let mut raw = RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let output = ctx.run(raw, |ctx| {
            for label in ["f-f-xA", "xxxxxA"] {
                ctx.debug_painter().text(
                    pos2(33., 46.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.),
                    hex(0xbbbbbb),
                );
            }
        });
        let starts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Mesh(m) if m.vertices.len() == 24 => Some(m.vertices[20].pos.x),
                _ => None,
            })
            .collect();
        // The cell begins two points before the glyph's origin.
        assert_eq!(starts, [33. + 36. - 2., 33. + 36. - 2. - 1. / scale]);
    }
}

#[cfg(all(test, target_os = "macos"))]
#[test]
fn native_text_uses_half_pixel_phases_and_shapes_marks() {
    use egui::{Align2, RawInput, Shape, pos2};
    let ctx = egui::Context::default();
    setup(&ctx, Theme::Dark);
    let mut raw = RawInput::default();
    raw.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(2.);
    let output = ctx.run(raw, |ctx| {
        let paint = ctx.debug_painter();
        for (n, label) in [
            "Session",
            "https://exam…",
            "-rw-r-----",
            "中文",
            "Cafe\u{0301}",
        ]
        .into_iter()
        .enumerate()
        {
            paint.text(
                pos2(33., 46. + n as f32 * 24.),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.),
                hex(0xbbbbbb),
            );
        }
    });
    let mut shapes = output.shapes.iter().map(|clipped| &clipped.shape);
    let Some(Shape::Mesh(session)) = shapes.next() else {
        panic!("expected native glyphs")
    };
    assert_eq!(session.vertices.len(), 7 * 4);
    let x = |n: usize| (session.vertices[n * 4].pos.x - session.vertices[0].pos.x) * 2.;
    assert_eq!([x(1), x(2), x(3), x(4)], [14., 28., 43., 57.]);
    assert_ne!(session.vertices[2 * 4].uv, session.vertices[3 * 4].uv);
    let mut meshes = |count: usize| {
        let Some(Shape::Vec(parts)) = shapes.next() else {
            panic!("expected prepared glyphs and a ligature")
        };
        let [Shape::Mesh(plain), Shape::Mesh(joined)] = parts.as_slice() else {
            panic!("expected two meshes")
        };
        assert_eq!(
            [plain.vertices.len(), joined.vertices.len()],
            [count * 4, 4]
        );
        plain.clone()
    };
    // The slashes of the 13-character URL are one glyph on the other page.
    // The first character of the host still starts eight advances in.
    let url = meshes(11);
    assert_eq!(
        url.vertices[6 * 4].pos.x - url.vertices[0].pos.x,
        8. * UI_ADVANCE
    );
    // Five trailing dashes make a triple and a pair, which substitutes first.
    let Some(Shape::Vec(mode)) = shapes.next() else {
        panic!("expected native mode glyphs")
    };
    assert!(matches!(&mode[1], Shape::Mesh(m) if m.vertices.len() == 2 * 4));
    let Some(Shape::Mesh(chinese)) = shapes.next() else {
        panic!("expected native Chinese glyphs")
    };
    assert_eq!(chinese.vertices.len(), 2 * 4);
    // The mark joins the letter before it: three prepared glyphs and "é".
    let Some(Shape::Vec(accent)) = shapes.next() else {
        panic!("expected a composed letter")
    };
    let counts = [3, 1].map(|n| n * 4);
    assert!(
        accent
            .iter()
            .zip(counts)
            .all(|(shape, count)| matches!(shape, Shape::Mesh(m) if m.vertices.len() == count))
    );
}
