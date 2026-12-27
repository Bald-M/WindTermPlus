use crate::settings::Theme;
use alacritty_terminal::{
    term::color::Colors,
    vte::ansi::{Color, Rgb},
};
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: Color32,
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
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                canvas: hex(0x101419),
                panel: hex(0x171c23),
                raised: hex(0x1d242d),
                line: hex(0x2b333d),
                hover: hex(0x29333d),
                text: hex(0xe0e6ef),
                muted: hex(0x99a7b9),
                accent: hex(0x5ae0bd),
                on_accent: hex(0x102a26),
                selected: hex(0x173b38),
                danger: hex(0xff8d98),
                amber: hex(0xecc782),
            }
        } else {
            Self {
                dark,
                canvas: hex(0xfdfefe),
                panel: hex(0xf1f4f7),
                raised: hex(0xffffff),
                line: hex(0xd8dfe5),
                hover: hex(0xe4e9ef),
                text: hex(0x1c2b3a),
                muted: hex(0x536676),
                accent: hex(0x007961),
                on_accent: Color32::WHITE,
                selected: hex(0xd2f1e7),
                danger: hex(0xba2a3d),
                amber: hex(0x936413),
            }
        }
    }

    pub fn ansi(self, index: usize) -> Color32 {
        let base = if self.dark {
            [
                0x343d4a, 0xff8292, 0x87dba0, 0xffd289, 0x80b5ff, 0xc8a2fa, 0x68d7dc, 0xc5d1de,
                0x788799, 0xff9ca9, 0xa5f0ae, 0xffe798, 0xa0caff, 0xe7b7ff, 0x86eced, 0xf7f9ff,
            ]
        } else {
            [
                0x18202a, 0xb6213b, 0x147043, 0x965308, 0x2159ba, 0x843ba4, 0x04747e, 0xd3dae2,
                0x5d6c79, 0xd83349, 0x058338, 0xaa640e, 0x1c70ce, 0xa037aa, 0x0a7f8b, 0xf6f6f6,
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
            258 => self.accent,
            259..=266 => hex(base[index - 259]).lerp_to_gamma(self.canvas, 0.35),
            267 if self.dark => Color32::WHITE,
            268 => self.muted,
            _ => self.text,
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
        Theme::Light => egui::ThemePreference::Light,
        Theme::System => egui::ThemePreference::System,
    });
}

pub fn setup(ctx: &egui::Context, theme: Theme) {
    let mut fonts = FontDefinitions::default();
    // Resolve system fonts locally. No proprietary fonts are shipped with the app.
    let mut add = |path: &str, name: &str, families: &[FontFamily], first: bool| {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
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
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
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
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    for variant in [egui::Theme::Dark, egui::Theme::Light] {
        let p = Palette::new(variant == egui::Theme::Dark);
        ctx.style_mut_of(variant, |style| {
            for (key, size) in [
                (TextStyle::Body, 14.),
                (TextStyle::Button, 14.),
                (TextStyle::Small, 12.),
                (TextStyle::Heading, 19.),
            ] {
                style.text_styles.insert(key, FontId::proportional(size));
            }
            style.spacing.item_spacing = egui::vec2(8., 7.);
            style.spacing.button_padding = egui::vec2(12., 7.);
            style.spacing.interact_size.y = 30.;
            style.interaction.tooltip_delay = 0.45;
            let v = &mut style.visuals;
            v.panel_fill = p.panel;
            v.window_fill = p.raised;
            v.window_stroke = Stroke::new(1.0_f32, p.line);
            v.window_corner_radius = 12.into();
            v.extreme_bg_color = p.canvas;
            v.faint_bg_color = p.panel;
            v.selection.bg_fill = p.selected;
            v.selection.stroke = Stroke::new(1.0_f32, p.accent);
            v.hyperlink_color = p.accent;
            v.override_text_color = Some(p.text);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                w.corner_radius = 6.into();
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
        for p in [light, dark] {
            assert_eq!(p.ansi(257), p.canvas);
            assert_eq!(p.ansi(256), p.text);
            assert_eq!(p.ansi(258), p.accent);
            assert_ne!(p.canvas, p.text);
        }
    }
}
