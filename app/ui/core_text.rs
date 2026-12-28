//! Native, half-pixel-positioned Roboto Mono for macOS. Layout, selection,
//! accessibility, fallback fonts and the IME remain owned by egui.
use eframe::egui::{
    self, Color32, ColorImage, Mesh, Rect, Shape, TextureHandle, TextureOptions, epaint::TextShape,
    pos2, vec2,
};
use objc2_core_foundation::{CFData, CGPoint};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColor, CGColorSpace, CGContext, CGDataProvider, CGFont,
    CGImageAlphaInfo, CGImageByteOrderInfo, kCGColorBlack, kCGColorSpaceSRGB,
};
use objc2_core_text::CTFont;
use std::ptr::{NonNull, null};

// 97 glyphs and three contextual forms at two phases, under the 2048-pixel
// limit, even at 32 pt on a Retina display or with all eight dialog inks.
const COLS: usize = 30;
const ROWS: usize = 7;
const URL_SLOT: usize = 2 * 97;
const DASH_PAIR: usize = URL_SLOT + 4;
const DASH_TRIPLE: usize = DASH_PAIR + 4;
const TINTS: [Color32; 8] = [
    Color32::WHITE,
    Color32::from_gray(187),
    Color32::from_gray(51),
    Color32::from_gray(68),
    Color32::from_gray(85),
    Color32::from_gray(128),
    Color32::from_gray(192),
    super::theme::ONE_KEY_INK,
];
fn tints(px: usize) -> &'static [Color32] {
    // Large terminal sizes do not need the extra dialog variants.
    match px {
        12 | 24 => &TINTS,
        ..=26 => &TINTS[..6],
        _ => &TINTS[..2],
    }
}
const FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoMono-Regular.ttf");

// Clipped labels and the log size field should retain the same typeface.
fn glyph_index(ch: char) -> Option<usize> {
    match ch {
        ' '..='~' => Some(ch as usize - 32),
        '…' => Some(95),
        '∞' => Some(96),
        _ => None,
    }
}

// Two samples per glyph. Padding leaves room for descenders and overhangs.
fn rasterize(px: usize, dark: bool) -> Option<ColorImage> {
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(FONT)))?;
    let face = CGFont::with_data_provider(&provider)?;
    // SAFETY: The face is retained and no transform is passed.
    let font = unsafe { CTFont::with_graphics_font(&face, px as f64, null(), None) };
    let cell_height = px * 3 / 2;
    let (width, height) = (px * COLS, cell_height * ROWS);
    let mut bgra = glyph_bitmap(width, height, |bitmap| {
        for ch in (' '..='~').chain(['…', '∞']) {
            let mut letter = ch as u16;
            let mut glyph = 0;
            // SAFETY: Both non-null pointers refer to one initialized element.
            if !unsafe {
                font.glyphs_for_characters(NonNull::from(&mut letter), NonNull::from(&mut glyph), 1)
            } {
                return None;
            }
            for phase in 0..2 {
                let index = glyph_index(ch)? * 2 + phase;
                let x = index % COLS * px + px / 6;
                let baseline = index / COLS * cell_height + px;
                CGContext::set_text_position(
                    Some(bitmap),
                    x as f64 + phase as f64 * 0.5,
                    (height - baseline) as f64,
                );
                let mut origin = CGPoint::ZERO;
                // SAFETY: The one glyph and position stay live for this call.
                unsafe {
                    font.draw_glyphs(
                        NonNull::from(&mut glyph),
                        NonNull::from(&mut origin),
                        1,
                        bitmap,
                    )
                };
            }
        }
        Some(())
    })?;
    // The regular face lacks the UI font's joined slashes and hyphens.
    // Put their two phases in the same atlas for tinting and clipping.
    if matches!(px, 12 | 24) {
        const SMALL: usize = 2 * 24 * 18;
        const PAIR: &[u8; SMALL + 2 * 48 * 36] =
            include_bytes!("../../assets/fonts/url-slashes.a8");
        let masks = if px == 12 {
            &PAIR[..SMALL]
        } else {
            &PAIR[SMALL..]
        };
        const DASHES: &[u8; 10 * (12 * 18 + 24 * 36)] =
            include_bytes!("../../assets/fonts/dashes.a8");
        let offset = if px == 12 { 0 } else { 10 * 12 * 18 };
        let (pairs, triples) =
            DASHES[offset..offset + 10 * px * cell_height].split_at(4 * px * cell_height);
        for (base, span, data) in [
            (URL_SLOT, 2, masks),
            (DASH_PAIR, 2, pairs),
            (DASH_TRIPLE, 3, triples),
        ] {
            for (phase, mask) in data.chunks_exact(span * px * cell_height).enumerate() {
                let slot = base + phase * span;
                let start = slot / COLS * cell_height * width + slot % COLS * px;
                for (y, line) in mask.chunks_exact(span * px).enumerate() {
                    for (x, &a) in line.iter().enumerate() {
                        bgra[4 * (start + y * width + x)] = 255 - a;
                    }
                }
            }
        }
    }
    // Pre-multiply the standard UI inks before compositing. Rounding each
    // component to 8 bits here keeps subpixel edges consistent with Core Text.
    let mut pixels = Vec::with_capacity(width * height * tints(px).len());
    let paper = super::theme::Palette::new(false);
    for &tint in tints(px) {
        // Trees on light panels share their ink with dark field hints.
        // Only light trees need rounding against gray backgrounds.
        let background = if tint == Color32::from_gray(68) && !dark {
            Some(paper.selected)
        } else if tint == paper.text
            || tint == paper.line
            || tint == Color32::from_gray(128)
            || tint == super::theme::ONE_KEY_INK
        {
            Some(paper.raised)
        } else {
            None
        };
        // The 256 coverage values repeat across glyphs and phases.
        let ramp: [Color32; 256] = std::array::from_fn(|alpha| {
            let a = alpha as u8;
            let mut ink = tint.gamma_multiply_u8(a);
            if let Some(bg) = background {
                let rounding = |bg| super::theme::blend_excess(bg, a);
                let mut delta = rounding(bg);
                if !dark && tint == paper.tree_ink() {
                    delta = delta.max(rounding(paper.panel));
                }
                if !dark && tint == paper.text {
                    // The light bands of table headers have different
                    // rounding boundaries. These corrections preserve white.
                    for tone in [239, 241, 247] {
                        delta = delta.max(rounding(Color32::from_gray(tone)));
                    }
                }
                if tint == super::theme::ONE_KEY_INK {
                    // The blue channel is zero. Adjust coverage instead of
                    // subtracting from ink, keeping the dark panel unchanged.
                    ink = Color32::from_rgba_premultiplied(ink.r(), ink.g(), 0, a + delta);
                } else {
                    // Moving neutral ink and alpha together preserves its
                    // result over the plain white editor and tree backgrounds.
                    let v = ink.r() - delta;
                    ink = Color32::from_rgba_premultiplied(v, v, v, a - delta);
                }
            }
            ink
        });
        pixels.extend(
            bgra.as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| ramp[255 - pixel[0] as usize]),
        );
    }
    Some(ColorImage::new([width, height * tints(px).len()], pixels))
}

fn glyph_bitmap(
    width: usize,
    height: usize,
    draw: impl FnOnce(&CGContext) -> Option<()>,
) -> Option<Vec<u8>> {
    // SAFETY: Both named constants are exported for the life of the process.
    let (space, black) = unsafe {
        (
            CGColorSpace::with_name(Some(kCGColorSpaceSRGB))?,
            CGColor::constant_color(Some(kCGColorBlack))?,
        )
    };
    let mut bgra = vec![255_u8; width * height * 4];
    let info = CGImageAlphaInfo::NoneSkipFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    {
        // SAFETY: The allocation covers every row at four bytes per pixel.
        // Only the bitmap context writes to it, and is dropped before we read.
        let bitmap = unsafe {
            CGBitmapContextCreate(
                bgra.as_mut_ptr().cast(),
                width,
                height,
                8,
                width * 4,
                Some(&space),
                info,
            )?
        };
        CGContext::set_should_antialias(Some(&bitmap), true);
        CGContext::set_should_smooth_fonts(Some(&bitmap), true);
        CGContext::set_fill_color_with_color(Some(&bitmap), Some(&black));
        draw(&bitmap)?;
    }
    Some(bgra)
}

// Window titles use the system title font and native shaping, including
// Core Text's fallback for localized titles and its own kerning rules.
// Light ink gets a heavier strike than black ink from font smoothing.
pub(super) fn window_title(label: &str, scale: usize, light: bool) -> Option<ColorImage> {
    use objc2_core_foundation::{
        CFAttributedString, CFDictionary, CFString, CFType, CGRect, CGSize,
    };
    use objc2_core_graphics::kCGColorWhite;
    use objc2_core_text::{
        CTFontUIFontType, CTLine, kCTFontAttributeName, kCTForegroundColorAttributeName,
    };
    use std::ptr::null_mut;

    let text = CFString::from_str(label);
    // SAFETY: Core Text retains the attributed string, its font and the
    // system constants. The three optional metrics can be null.
    let (line, advance) = unsafe {
        let font = CTFont::new_ui_font_for_language(CTFontUIFontType::WindowTitle, 13., None)?;
        let ink = CGColor::constant_color(Some(if light { kCGColorWhite } else { kCGColorBlack }))?;
        let attrs = CFDictionary::<CFString, CFType>::from_slices(
            &[kCTFontAttributeName, kCTForegroundColorAttributeName],
            &[(*font).as_ref(), (*ink).as_ref()],
        );
        let title = CFAttributedString::new(None, Some(&text), Some(attrs.as_opaque()))?;
        let line = CTLine::with_attributed_string(&title);
        let advance = line.typographic_bounds(null_mut(), null_mut(), null_mut());
        (line, advance)
    };
    let width = ((advance / 2.).ceil() as usize + 2) * 2;
    let size = [width * scale, 28 * scale];
    let bgra = glyph_bitmap(size[0], size[1], |bitmap| {
        if light {
            let page = CGSize::new(size[0] as f64, size[1] as f64);
            CGContext::fill_rect(Some(bitmap), CGRect::new(CGPoint::ZERO, page));
        }
        let x = ((width as f64 - advance) / 2.).floor();
        CGContext::scale_ctm(Some(bitmap), scale as f64, scale as f64);
        CGContext::set_should_subpixel_position_fonts(Some(bitmap), true);
        CGContext::set_text_position(Some(bitmap), x, 10.);
        // SAFETY: Both the retained line and the bitmap are live until draw returns.
        unsafe { line.draw(bitmap) };
        Some(())
    })?;
    let mask = bgra
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| Color32::from_white_alpha(if light { pixel[0] } else { 255 - pixel[0] }))
        .collect();
    Some(ColorImage::new(size, mask))
}

// Retain just the coverage plane for labels which must be composited
// with a colored surface before the final display-space conversion.
fn label_alpha(atlas: &ColorImage, px: usize) -> Vec<u8> {
    atlas.pixels[..atlas.width() * (px * 3 / 2) * ROWS]
        .iter()
        .map(Color32::a)
        .collect()
}

// Light active rows and hover-only rows need separate ink. The latter
// rounds differently from the protocol tabs even at the same text color.
// Extra planes in the main 2× atlas would exceed its 2048-pixel limit.
fn row_inks(alpha: &[u8], px: usize) -> ColorImage {
    let paper = super::theme::Palette::new(false);
    let mut pixels = Vec::with_capacity(alpha.len() * 2);
    pixels.extend(alpha.iter().map(|&a| paper.tree_ink().gamma_multiply_u8(a)));
    pixels.extend(alpha.iter().map(|&a| {
        let delta = super::theme::blend_excess(paper.selected, a);
        let v = paper.text.gamma_multiply_u8(a).r() - delta;
        Color32::from_rgba_premultiplied(v, v, v, a - delta)
    }));
    ColorImage::new([px * COLS, ROWS * px * 3], pixels)
}

fn centered_mask(alpha: &[u8], label: &str, height: usize, width: usize) -> Option<Vec<u8>> {
    if !matches!(height, 24 | 48) {
        return None;
    }
    let shortcut = label.starts_with('&');
    let label = label.strip_prefix('&').unwrap_or(label);
    let px = height / 2;
    let cell_height = px * 3 / 2;
    let scale = px as f32 / 12.;
    let start = (width as f32 - super::theme::ui_width(label) * scale) / 2.;
    if !label.is_ascii()
        || label.is_empty()
        || label.contains('&')
        || start < (px / 6) as f32
        || alpha.len() != COLS * px * cell_height * ROWS
    {
        return None;
    }
    let mut result = vec![0; width * height];
    let top = (px as f32 * 0.375).round() as usize;
    let mut x = start;
    for (i, ch) in label.chars().enumerate() {
        let mut phase = (x * 2.).floor() as usize;
        x += super::theme::glyph_advance(ch, 12.) * scale;
        if shortcut && i == 0 {
            phase &= !1;
            let scale = height / 24;
            let x = (phase / 2) / scale * scale;
            let y = 19 * scale;
            result[y * width + x..y * width + x + 7 * scale].fill(if scale == 1 {
                147
            } else {
                255
            });
        }
        let slot = glyph_index(ch)? * 2 + phase % 2;
        let left = phase / 2 - px / 6;
        let src = (slot / COLS * cell_height * COLS + slot % COLS) * px;
        let n = px.min(width - left);
        for y in 0..cell_height {
            let source = src + y * px * COLS;
            let dest = (top + y) * width + left;
            for (to, &a) in result[dest..dest + n]
                .iter_mut()
                .zip(&alpha[source..source + n])
            {
                *to = (*to).max(a);
            }
        }
    }
    Some(result)
}

#[derive(Default)]
pub(super) struct NativeText {
    scale: f32,
    dark: bool,
    pub(super) terminal_size: f32,
    atlases: Vec<(usize, Option<TextureHandle>)>,
    label_alpha: Vec<u8>,
    highlight: Option<TextureHandle>,
}

impl NativeText {
    pub(super) fn button_mask(&self, label: &str, height: usize, width: usize) -> Option<Vec<u8>> {
        if height as f32 != self.scale * 24. {
            return None;
        }
        centered_mask(&self.label_alpha, label, height, width)
    }

    fn glyphs(&self, t: &TextShape) -> Option<Mesh> {
        let [section] = t.galley.job.sections.as_slice() else {
            return None;
        };
        let [row] = t.galley.rows.as_slice() else {
            return None;
        };
        let format = &section.format;
        let size = format.font_id.size;
        let px = (size * self.scale).round() as usize;
        let atlas = self.atlases.iter().find(|(n, _)| *n == px)?.1.as_ref()?;
        if t.angle != 0.
            || t.opacity_factor != 1.
            || !t.underline.is_empty()
            || format.italics
            || format.extra_letter_spacing != 0.
            || section.leading_space != 0.
            || row.visuals.glyph_vertex_range != (0..row.visuals.mesh.vertices.len())
            || !row.glyphs.iter().all(|g| glyph_index(g.chr).is_some())
        {
            return None;
        }
        let uncolored = format.color == Color32::PLACEHOLDER && t.override_text_color.is_none();
        let color = if uncolored {
            t.fallback_color
        } else {
            t.override_text_color.unwrap_or(format.color)
        };
        let paper = super::theme::Palette::new(false);
        let (atlas, tone, rows, color) = if uncolored
            && size == 12.
            && (color == paper.tree_ink() || color == paper.text)
            && let Some(highlight) = &self.highlight
        {
            (
                highlight,
                usize::from(color == paper.text),
                (2 * ROWS) as f32,
                Color32::WHITE,
            )
        } else {
            let tints = tints(px);
            let tone = tints.iter().position(|&v| color == v).unwrap_or(0);
            let color = if tone != 0 { Color32::WHITE } else { color };
            (atlas, tone, (ROWS * tints.len()) as f32, color)
        };
        let mut mesh = Mesh::with_texture(atlas.id());
        mesh.reserve_vertices(row.glyphs.len() * 4);
        mesh.reserve_triangles(row.glyphs.len() * 2);
        let origin = (t.pos.x + row.pos.x) * self.scale;
        let left = origin.floor();
        let baseline =
            ((t.pos.y + row.pos.y + row.size.y * 0.5 + size * 0.375) * self.scale).round();
        // Round the drawing position, never the pen itself. Terminal cells
        // have independent origins supplied by the fixed column grid.
        let mut pen = origin - left;
        let cell = vec2(px as f32, (px * 3 / 2) as f32) / self.scale;
        // These outlines are anchored on their final character. A run of
        // hyphens takes triples before pairs, as in "-rw-r-----".
        let contextual = size == 12. && matches!(px, 12 | 24);
        let mut index = 0;
        while let Some(glyph) = row.glyphs.get(index) {
            let next = |n: usize| row.glyphs.get(index + n).map(|g| g.chr);
            let (base, count) = match glyph.chr {
                '/' if contextual
                    && index > 0
                    && row.glyphs[index - 1].chr == ':'
                    && next(1) == Some('/') =>
                {
                    (URL_SLOT, 2)
                }
                '-' if contextual && next(1) == Some('-') => {
                    if next(2) == Some('-') {
                        (DASH_TRIPLE, 3)
                    } else {
                        (DASH_PAIR, 2)
                    }
                }
                ch => (glyph_index(ch)? * 2, 1),
            };
            let advance = if count == 1 {
                super::theme::glyph_advance(glyph.chr, size)
            } else {
                super::theme::UI_ADVANCE
            } * self.scale;
            pen += (count - 1) as f32 * advance;
            let phase = (pen * 2.).floor() as usize;
            pen += advance;
            index += count;
            if glyph.chr == ' ' {
                continue;
            }
            let slot = base + (phase % 2) * count;
            let offset = if count == 1 { px / 6 } else { count * px / 2 };
            let span = count as f32;
            let uv = Rect::from_min_size(
                pos2(
                    (slot % COLS) as f32 / COLS as f32,
                    (slot / COLS + tone * ROWS) as f32 / rows,
                ),
                vec2(span / COLS as f32, 1. / rows),
            );
            let at = pos2(
                left + (phase / 2) as f32 - offset as f32,
                baseline - px as f32,
            ) / self.scale;
            mesh.add_rect_with_uv(
                Rect::from_min_size(at, vec2(cell.x * span, cell.y)),
                uv,
                color,
            );
        }
        Some(mesh)
    }
}

impl egui::Plugin for NativeText {
    fn debug_name(&self) -> &'static str {
        "Core Text"
    }

    fn on_end_pass(&mut self, ctx: &egui::Context) {
        let dark = ctx.style().visuals.dark_mode;
        if self.scale != ctx.pixels_per_point() || self.dark != dark {
            self.scale = ctx.pixels_per_point();
            self.dark = dark;
            self.atlases.clear();
            self.label_alpha.clear();
            self.highlight = None;
        }
        if ctx.input(|i| i.viewport().native_pixels_per_point.is_none())
            || !matches!(self.scale, 1. | 2.)
        {
            self.atlases.clear();
            self.highlight = None;
            return;
        }
        let sizes = [12., 13., self.terminal_size].map(|size| (size * self.scale).round() as usize);
        self.atlases.retain(|(n, _)| sizes.contains(n));
        for px in sizes {
            if (10..=64).contains(&px) && !self.atlases.iter().any(|(n, _)| *n == px) {
                let texture = rasterize(px, dark).map(|pixels| {
                    if px == sizes[0] {
                        self.label_alpha = label_alpha(&pixels, px);
                        if !dark {
                            self.highlight = Some(ctx.load_texture(
                                "Roboto Mono selection",
                                row_inks(&self.label_alpha, px),
                                TextureOptions::NEAREST,
                            ));
                        }
                    }
                    ctx.load_texture("Roboto Mono", pixels, TextureOptions::NEAREST)
                });
                self.atlases.push((px, texture));
            }
        }
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if self.atlases.is_empty() {
            return;
        }
        for clipped in &mut output.shapes {
            if let Shape::Text(t) = &clipped.shape
                && let Some(mesh) = self.glyphs(t)
            {
                clipped.shape = Shape::Mesh(mesh.into());
            }
        }
    }
}

#[test]
fn colored_labels_preblend_over_either_sheet_without_changing_the_glyph() {
    let orange = Color32::from_rgb(255, 140, 0);
    for px in [12, 24] {
        let image = rasterize(px, false).unwrap();
        let plane = image.width() * ROWS * (px * 3 / 2);
        assert!(image.width() <= 2048 && image.height() <= 2048);
        assert!(image.height() >= ROWS * (px * 3 / 2) * 8);
        for i in 0..plane {
            let alpha = image.pixels[i].a();
            let ink = image.pixels[7 * plane + i];
            for bg in [28, 236] {
                let expected = orange.gamma_multiply_u8(alpha);
                let bias = super::theme::attenuate(bg, 255 - alpha);
                let actual = Color32::from_gray(bg).blend(ink);
                assert_eq!(
                    actual,
                    Color32::from_rgb(expected.r() + bias, expected.g() + bias, bias),
                    "alpha {alpha} over {bg}"
                );
            }
        }
    }
}

#[test]
fn url_solidus_pair_has_two_native_phases_without_touching_the_infinity_glyph() {
    for px in [12, 24] {
        let image = rasterize(px, true).unwrap();
        let mut counts = [0; 2];
        for (phase, count) in counts.iter_mut().enumerate() {
            let start = URL_SLOT + 2 * phase;
            let x = start % COLS * px;
            let y = start / COLS * (px * 3 / 2);
            assert!(x + 2 * px <= image.width());
            assert!(y + px * 3 / 2 <= ROWS * (px * 3 / 2));
            for j in y..y + px * 3 / 2 {
                for i in x..x + 2 * px {
                    *count += usize::from(image[(i, j)].a() != 0);
                }
            }
        }
        assert!(counts.iter().all(|&n| n > 2 * px));
    }
}

#[test]
fn the_log_size_and_elided_labels_have_their_own_glyphs() {
    let pixels = rasterize(24, false).unwrap();
    for ch in ['…', '∞'] {
        let i = glyph_index(ch).unwrap();
        assert!(i > glyph_index('~').unwrap());
        for slot in [i * 2, i * 2 + 1] {
            assert!(slot < ROWS * COLS);
            let (x, y) = (slot % COLS * 24, slot / COLS * 36);
            assert!((y..y + 36).any(|j| (x..x + 24).any(|k| pixels[(k, j)].a() != 0)));
        }
    }
    assert_ne!(glyph_index('…'), glyph_index('∞'));
}

#[test]
fn highlighted_text_preserves_the_glyph_mask_for_the_row_color() {
    use egui::{RawInput, ViewportId};
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Light);
    for px in [24, 12] {
        let mut raw = RawInput::default();
        raw.viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(px as f32 / 12.);
        let ink = super::theme::Palette::new(false).tree_ink();
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect = Rect::from_min_size(pos2(22., 34.), vec2(180., 24.));
                super::widgets::highlighted_label(ui, rect, "Authentication", ink);
            });
        });
        let mesh = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Mesh(m) if m.vertices.len() == "Authentication".len() * 4 => Some(m),
                _ => None,
            })
            .expect("native selection text");
        let (_, texture) = out
            .textures_delta
            .set
            .iter()
            .find(|(id, _)| *id == mesh.texture_id)
            .expect("selection atlas");
        let egui::ImageData::Color(image) = &texture.image;
        // Alpha 47 must yield 170 on a focused row. Reusing the panel's
        // preblended ink gives 169, and tinting a white mask loses precision.
        assert!(mesh.vertices.iter().all(|v| v.color == Color32::WHITE));
        assert_eq!(image.size, [px * COLS, px * 3 * ROWS]);
        let glyphs = rasterize(px, false).unwrap();
        let (active, hover) = image.pixels.split_at(image.pixels.len() / 2);
        for ((mask, pixel), hovered) in glyphs.pixels.iter().zip(active).zip(hover) {
            for bg in [192, 207, 217] {
                let expected = super::theme::attenuate(68, mask.a())
                    + super::theme::attenuate(bg, 255 - mask.a());
                assert_eq!(Color32::from_gray(bg).blend(*pixel).r(), expected);
            }
            let expected = super::theme::attenuate(51, mask.a())
                + super::theme::attenuate(223, 255 - mask.a());
            assert_eq!(Color32::from_gray(223).blend(*hovered).r(), expected);
        }
    }
}

#[test]
fn selected_list_ink_tracks_the_background_without_darkening_hints() {
    let plane = COLS * ROWS * 24 * 36;
    for (dark, bg) in [
        (false, 223),
        (false, 236),
        (false, 255),
        (true, 28),
        (true, 51),
    ] {
        let image = rasterize(24, dark).unwrap();
        for (mask, pixel) in image.pixels[..plane].iter().zip(&image.pixels[3 * plane..]) {
            let a = mask.a();
            let expected = super::theme::attenuate(68, a) + super::theme::attenuate(bg, 255 - a);
            assert_eq!(
                Color32::from_gray(bg).blend(*pixel).r(),
                expected,
                "{bg}, {a}"
            );
        }
    }
}

#[test]
fn table_text_rounds_on_the_header_highlight_as_well_as_the_panel() {
    for px in [12, 24] {
        let image = rasterize(px, false).unwrap();
        let plane = COLS * ROWS * px * (px * 3 / 2);
        for (mask, ink) in image.pixels[..plane].iter().zip(&image.pixels[2 * plane..]) {
            let a = mask.a();
            for bg in [220, 236, 239, 241, 245, 247, 255] {
                let expected =
                    super::theme::attenuate(51, a) + super::theme::attenuate(bg, 255 - a);
                assert_eq!(
                    Color32::from_gray(bg).blend(*ink).r(),
                    expected,
                    "alpha {a} on {bg}"
                );
            }
        }
    }
}

#[test]
fn light_ink_rounds_correctly_on_the_panel_and_on_white_paper() {
    let image = rasterize(24, false).unwrap();
    let plane = COLS * ROWS * 24 * 36;
    let i = image.pixels[..plane]
        .iter()
        .position(|p| p.a() == 47)
        .unwrap();
    let ink = image.pixels[2 * plane + i];
    assert_eq!(Color32::from_gray(236).blend(ink).r(), 201);
    assert_eq!(Color32::WHITE.blend(ink).r(), 217);
    let disabled = image.pixels[5 * plane + i];
    for bg in [236, 245] {
        let paper = Color32::from_gray(bg);
        let expected = super::theme::attenuate(128, 47) + super::theme::attenuate(bg, 208);
        assert_eq!(paper.blend(disabled).r(), expected);
    }
}

#[test]
fn centered_label_uses_the_native_half_pixel_phase() {
    let atlas = rasterize(24, true).unwrap();
    let alpha = label_alpha(&atlas, 24);
    let mask = centered_mask(&alpha, "Save", 48, 80).unwrap();
    assert!(mask[..15 * 80].iter().all(|&a| a == 0));
    assert!(mask[15 * 80..16 * 80].iter().any(|&a| a != 0));
    assert!(mask[33 * 80..34 * 80].iter().any(|&a| a != 0));
    assert!(mask[34 * 80..].iter().all(|&a| a == 0));
    assert!(centered_mask(&alpha, "保存", 48, 80).is_none());
    assert!(centered_mask(&alpha, "too wide", 48, 8).is_none());
    let view = centered_mask(&alpha, "&View", 48, 80).unwrap();
    assert_eq!(
        view[38 * 80..39 * 80].iter().filter(|&&a| a == 255).count(),
        14
    );
}

#[test]
fn native_title_keeps_its_bold_weight_and_supports_both_languages() {
    for scale in [1, 2] {
        for label in ["New Session", "新建会话"] {
            let mask = window_title(label, scale, false).unwrap();
            assert_eq!(mask.height(), 28 * scale);
            let ink = mask.pixels.iter().filter(|p| p.a() > 100).count();
            assert!(ink > 100 * scale * scale);
            let light = window_title(label, scale, true).unwrap();
            let weight =
                |image: &ColorImage| -> u32 { image.pixels.iter().map(|p| u32::from(p.a())).sum() };
            assert!(weight(&light) > weight(&mask));
            assert!(
                mask.pixels[..4 * scale * mask.width()]
                    .iter()
                    .all(|p| p.a() == 0)
            );
        }
    }
}

#[test]
fn status_icons_are_transparent_native_color_glyphs_at_both_backing_scales() {
    for scale in [1, 2] {
        for scalar in ['🐛', '🔒'] {
            let image = emoji(scalar, scale).unwrap();
            assert_eq!(image.size, [24 * scale; 2]);
            assert_eq!(image.pixels[0], Color32::TRANSPARENT);
            let advance = 29 * scale / 2;
            assert!(
                image
                    .pixels
                    .chunks_exact(image.width())
                    .all(|row| { row[4 * scale + advance..].iter().all(|p| p.a() == 0) })
            );
            assert!(
                image
                    .pixels
                    .iter()
                    .any(|p| p.a() == 255 && p.r().abs_diff(p.b()) > 15)
            );
        }
    }
}

/// Draw a single color glyph without shipping a bitmap from a system font.
/// The canvas includes padding for the glyph's overhang and descent.
pub(super) fn emoji(ch: char, scale: usize) -> Option<ColorImage> {
    use objc2_core_foundation::{CFString, CGRect, CGSize};
    let name = CFString::from_str("Apple Color Emoji");
    // Core Text selects a different bitmap strike on the single-scale
    // display. Using the Retina point size there would overfill the cell.
    let size = if scale == 1 { 12 } else { 15 * scale };
    // SAFETY: The name lives through the call and a null matrix means identity.
    let font = unsafe { CTFont::with_name(&name, size as f64, null()) };
    let mut codes = [0u16; 2];
    let n = ch.encode_utf16(&mut codes).len();
    let mut glyphs = [0; 2];
    // SAFETY: Both arrays have room for the one or two UTF-16 code units.
    unsafe {
        font.glyphs_for_characters(
            NonNull::from(&mut codes).cast(),
            NonNull::from(&mut glyphs).cast(),
            n as isize,
        )
    };
    if glyphs[0] == 0 {
        return None;
    }
    symbol_bitmap(24 * scale, |bitmap| {
        // The status glyph has a 14.5-point advance. Mask the fractional
        // overhang before uploading so it cannot bleed into the label.
        let limit = (4 * scale + 29 * scale / 2) as f64;
        CGContext::clip_to_rect(
            Some(bitmap),
            CGRect::new(CGPoint::ZERO, CGSize::new(limit, (24 * scale) as f64)),
        );
        CGContext::set_should_antialias(Some(bitmap), true);
        CGContext::set_should_smooth_fonts(Some(bitmap), false);
        CGContext::set_text_position(Some(bitmap), (4 * scale) as f64, (7 * scale) as f64);
        let mut origin = CGPoint::ZERO;
        // SAFETY: A surrogate pair maps to a single glyph in slot zero.
        unsafe {
            font.draw_glyphs(
                NonNull::from(&mut glyphs[0]),
                NonNull::from(&mut origin),
                1,
                bitmap,
            )
        };
    })
}

// Average the original premultiplied samples together. Dividing after
// each axis separately would lose a level at some diagonal edges.
fn half_size_document(source: &ColorImage) -> ColorImage {
    let [w, h] = source.size.map(|n| n / 2);
    let mut result = ColorImage::filled([w, h], Color32::TRANSPARENT);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0_u16; 4];
            for (dx, dy) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let pixel = source[(x * 2 + dx, y * 2 + dy)];
                for (v, c) in sum.iter_mut().zip(pixel.to_array()) {
                    *v += u16::from(c);
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / 4) as u8);
            result[(x, y)] = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
    result
}

#[test]
fn document_reduction_averages_premultiplied_components_before_rounding() {
    let mut source = ColorImage::filled([4; 2], Color32::TRANSPARENT);
    source[(1, 0)] = Color32::from_rgba_premultiplied(121, 33, 5, 129);
    source[(0, 1)] = Color32::from_rgba_premultiplied(119, 25, 10, 122);
    source[(3, 3)] = Color32::WHITE;
    let reduced = half_size_document(&source);
    assert_eq!(reduced.size, [2; 2]);
    assert_eq!(reduced[(0, 0)].to_array(), [60, 14, 3, 62]);
    assert_eq!(reduced[(1, 1)].to_array(), [63; 4]);
    assert_eq!(reduced[(0, 1)], Color32::TRANSPARENT);
}

/// Request the system illustration by type only. Finder never needs a
/// path or access to the actual item. None denotes the folder glyph.
pub(super) fn file_symbol(file: Option<(&str, bool)>, scale: usize) -> Option<ColorImage> {
    use objc2_app_kit::{NSImage, NSImageNameFolder, NSWorkspace};
    use objc2_core_foundation::{CGRect, CGSize};
    use objc2_foundation::NSString;
    use objc2_uniform_type_identifiers::UTType;
    objc2::MainThreadMarker::new()?;
    let artwork = if let Some((ext, executable)) = file {
        let kind = if ext.is_empty() && executable {
            UTType::typeWithIdentifier(&NSString::from_str("public.unix-executable"))
        } else {
            UTType::typeWithFilenameExtension(&NSString::from_str(ext))
        }
        .or_else(|| UTType::typeWithIdentifier(&NSString::from_str("public.data")))?;
        NSWorkspace::sharedWorkspace().iconForContentType(&kind)
    } else {
        // SAFETY: AppKit owns the constant for the duration of the process.
        NSImage::imageNamed(unsafe { NSImageNameFolder })?
    };
    // Documents use the 2x version of the 32-point icon, executables
    // the 1x version. A 16-point icon at 2x has the same pixel count
    // as the latter but can have different text, margins and shadows.
    let document = file.is_some_and(|(_, executable)| !executable) && scale <= 2;
    let side = if document { 64 } else { 16 * scale.max(2) };
    let points = if file.is_some() { 32. } else { 16. };
    let mut proposed = CGRect::new(CGPoint::ZERO, CGSize::new(points, points));
    let representations = artwork.representations();
    let exact = (0..representations.count())
        .map(|i| representations.objectAtIndex(i))
        .find(|rep| {
            rep.size() == proposed.size
                && rep.pixelsWide() == side as isize
                && rep.pixelsHigh() == side as isize
        });
    // SAFETY: Both calls receive a writable rectangle and neither
    // a graphics context nor hints. AppKit can synthesize a missing size.
    let icon = unsafe {
        exact
            .and_then(|rep| rep.CGImageForProposedRect_context_hints(&mut proposed, None, None))
            .or_else(|| artwork.CGImageForProposedRect_context_hints(&mut proposed, None, None))?
    };
    let destination = CGRect::new(CGPoint::ZERO, CGSize::new(side as f64, side as f64));
    let image = symbol_bitmap(side, |canvas| {
        CGContext::draw_image(Some(canvas), destination, Some(&icon));
    })?;
    let image = if document {
        half_size_document(&image)
    } else {
        image
    };
    // The 1x file tree samples the upper-left pixel of each 2x2 cell.
    if scale == 1 {
        return Some(ColorImage::new(
            [16; 2],
            image
                .pixels
                .as_chunks::<32>()
                .0
                .iter()
                .step_by(2)
                .flat_map(|row| row.iter().step_by(2).copied())
                .collect(),
        ));
    }
    Some(image)
}

fn symbol_bitmap(side: usize, draw: impl FnOnce(&CGContext)) -> Option<ColorImage> {
    let mut pixels = vec![0u8; side * side * 4];
    let flags = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    {
        // SAFETY: The context uses a valid sRGB color space and a four-byte
        // BGRA backing store. Release the context before reading the pixels.
        let bitmap = unsafe {
            let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB))?;
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                side,
                side,
                8,
                4 * side,
                Some(&space),
                flags,
            )?
        };
        draw(&bitmap);
    }
    Some(ColorImage::new(
        [side; 2],
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[b, g, r, a]| Color32::from_rgba_premultiplied(r, g, b, a))
            .collect(),
    ))
}
