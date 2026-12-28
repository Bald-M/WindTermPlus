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

// 96 glyphs at two phases. This grid keeps both axes under the 2048-pixel
// limit, even at 32 pt on a Retina display or with all seven dialog inks.
const COLS: usize = 24;
const ROWS: usize = 8;
// The neutral tints cover normal text on both themes and secondary labels.
const TINTS: [u8; 7] = [255, 187, 51, 68, 85, 128, 192];
fn tints(px: usize) -> &'static [u8] {
    // Large terminal sizes do not need the extra dialog variants.
    match px {
        12 | 24 => &TINTS,
        ..=26 => &TINTS[..6],
        _ => &TINTS[..2],
    }
}
const FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoMono-Regular.ttf");

// The last pair of cells holds the ellipsis used by elided table cells and
// tab titles. Keep the rest of the run on the same font when it is clipped.
fn glyph_index(ch: char) -> Option<usize> {
    match ch {
        ' '..='~' => Some(ch as usize - 32),
        '…' => Some(95),
        _ => None,
    }
}

// Two samples per glyph. Padding leaves room for descenders and overhangs.
fn rasterize(px: usize) -> Option<ColorImage> {
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(FONT)))?;
    let face = CGFont::with_data_provider(&provider)?;
    // SAFETY: The face is retained and no transform is passed.
    let font = unsafe { CTFont::with_graphics_font(&face, px as f64, null(), None) };
    let cell_height = px * 3 / 2;
    let (width, height) = (px * COLS, cell_height * ROWS);
    let bgra = glyph_bitmap(width, height, |bitmap| {
        for ch in (' '..='~').chain(['…']) {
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
    // Pre-multiply the standard UI inks before compositing. Rounding each
    // component to 8 bits here keeps subpixel edges consistent with Core Text.
    let mut pixels = Vec::with_capacity(width * height * tints(px).len());
    let paper = super::theme::Palette::new(false);
    for &tint in tints(px) {
        for pixel in bgra.as_chunks::<4>().0 {
            let mut a = 255 - pixel[0];
            let mut v = ((u16::from(a) * u16::from(tint) + 127) / 255) as u8;
            if tint == paper.text.r() || tint == paper.line.r() {
                // Compensate for the panel's background rounding. Moving
                // alpha and premultiplied ink equally preserves the result
                // when this glyph is drawn over a white input or tree.
                let base = paper.raised.r();
                let gpu = ((u16::from(255 - a) * u16::from(base) + 127) / 255) as u8;
                let delta = gpu
                    .saturating_sub(super::theme::attenuate(base, 255 - a))
                    .min(v);
                a -= delta;
                v -= delta;
            }
            pixels.push(Color32::from_rgba_premultiplied(v, v, v, a));
        }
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
pub(super) fn window_title(label: &str, scale: usize) -> Option<ColorImage> {
    use objc2_core_foundation::{CFAttributedString, CFDictionary, CFString};
    use objc2_core_text::{CTFontUIFontType, CTLine, kCTFontAttributeName};
    use std::ptr::null_mut;

    let text = CFString::from_str(label);
    // SAFETY: Core Text retains the attributed string, its font and the
    // system constants. The three optional metrics can be null.
    let (line, advance) = unsafe {
        let font = CTFont::new_ui_font_for_language(CTFontUIFontType::WindowTitle, 13., None)?;
        let attrs = CFDictionary::from_slices(&[kCTFontAttributeName], &[&*font]);
        let title = CFAttributedString::new(None, Some(&text), Some(attrs.as_opaque()))?;
        let line = CTLine::with_attributed_string(&title);
        let advance = line.typographic_bounds(null_mut(), null_mut(), null_mut());
        (line, advance)
    };
    let width = ((advance / 2.).ceil() as usize + 2) * 2;
    let size = [width * scale, 28 * scale];
    let bgra = glyph_bitmap(size[0], size[1], |bitmap| {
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
        .map(|pixel| Color32::from_white_alpha(255 - pixel[0]))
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

fn centered_mask(alpha: &[u8], label: &str, height: usize, width: usize) -> Option<Vec<u8>> {
    if !matches!(height, 24 | 48) {
        return None;
    }
    let shortcut = label.starts_with('&');
    let label = label.strip_prefix('&').unwrap_or(label);
    let px = height / 2;
    let cell_height = px * 3 / 2;
    let advance = super::theme::UI_ADVANCE * px as f32 / 12.;
    let start = (width as f32 - label.len() as f32 * advance) / 2.;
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
    for (i, ch) in label.chars().enumerate() {
        let mut phase = ((start + i as f32 * advance) * 2.).floor() as usize;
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
    pub(super) terminal_size: f32,
    atlases: Vec<(usize, Option<TextureHandle>)>,
    label_alpha: Vec<u8>,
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
        let color = t
            .override_text_color
            .unwrap_or(if format.color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                format.color
            });
        let tints = tints(px);
        let tone = tints
            .iter()
            .position(|&v| color == Color32::from_gray(v))
            .unwrap_or(0);
        let rows = (ROWS * tints.len()) as f32;
        let color = if tone != 0 { Color32::WHITE } else { color };
        let mut mesh = Mesh::with_texture(atlas.id());
        mesh.reserve_vertices(row.glyphs.len() * 4);
        mesh.reserve_triangles(row.glyphs.len() * 2);
        let origin = (t.pos.x + row.pos.x) * self.scale;
        let left = origin.floor();
        let baseline =
            ((t.pos.y + row.pos.y + row.size.y * 0.5 + size * 0.375) * self.scale).round();
        // Roboto Mono has a 1229-unit advance in a 2048-unit em. Quantize the
        // logical advance once to 26.6 fixed-point, then position each glyph
        // independently so rounding never accumulates along a line.
        let advance = (size * 1229. / 2048. * 64.).floor() / 64. * self.scale;
        let cell = vec2(px as f32, (px * 3 / 2) as f32) / self.scale;
        for (i, glyph) in row.glyphs.iter().enumerate() {
            if glyph.chr == ' ' {
                continue;
            }
            let phase = ((origin - left + i as f32 * advance) * 2.).floor() as usize;
            let slot = glyph_index(glyph.chr)? * 2 + phase % 2;
            let uv = Rect::from_min_size(
                pos2(
                    (slot % COLS) as f32 / COLS as f32,
                    (slot / COLS + tone * ROWS) as f32 / rows,
                ),
                vec2(1. / COLS as f32, 1. / rows),
            );
            let at = pos2(
                left + (phase / 2) as f32 - (px / 6) as f32,
                baseline - px as f32,
            ) / self.scale;
            mesh.add_rect_with_uv(Rect::from_min_size(at, cell), uv, color);
        }
        Some(mesh)
    }
}

impl egui::Plugin for NativeText {
    fn debug_name(&self) -> &'static str {
        "Core Text"
    }

    fn on_end_pass(&mut self, ctx: &egui::Context) {
        if self.scale != ctx.pixels_per_point() {
            self.scale = ctx.pixels_per_point();
            self.atlases.clear();
            self.label_alpha.clear();
        }
        if ctx.input(|i| i.viewport().native_pixels_per_point.is_none())
            || !matches!(self.scale, 1. | 2.)
        {
            self.atlases.clear();
            return;
        }
        let sizes = [12., 13., self.terminal_size].map(|size| (size * self.scale).round() as usize);
        self.atlases.retain(|(n, _)| sizes.contains(n));
        for px in sizes {
            if (10..=64).contains(&px) && !self.atlases.iter().any(|(n, _)| *n == px) {
                let texture = rasterize(px).map(|pixels| {
                    if px == sizes[0] {
                        self.label_alpha = label_alpha(&pixels, px);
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
fn light_ink_rounds_correctly_on_the_panel_and_on_white_paper() {
    let image = rasterize(24).unwrap();
    let plane = COLS * ROWS * 24 * 36;
    let i = image.pixels[..plane]
        .iter()
        .position(|p| p.a() == 47)
        .unwrap();
    let ink = image.pixels[2 * plane + i];
    assert_eq!(Color32::from_gray(236).blend(ink).r(), 201);
    assert_eq!(Color32::WHITE.blend(ink).r(), 217);
}

#[test]
fn centered_label_uses_the_native_half_pixel_phase() {
    let atlas = rasterize(24).unwrap();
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
            let mask = window_title(label, scale).unwrap();
            assert_eq!(mask.height(), 28 * scale);
            let ink = mask.pixels.iter().filter(|p| p.a() > 100).count();
            assert!(ink > 100 * scale * scale);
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
    use objc2_core_foundation::CFString;
    let name = CFString::from_str("Apple Color Emoji");
    // SAFETY: The name lives through the call and a null matrix means identity.
    let font = unsafe { CTFont::with_name(&name, (15 * scale) as f64, null()) };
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

/// Ask AppKit for its generic folder artwork. This does not look up a
/// filename or any user-specific Finder icon.
pub(super) fn folder(scale: usize) -> Option<ColorImage> {
    use objc2_app_kit::{NSImage, NSImageNameFolder};
    use objc2_core_foundation::{CGRect, CGSize};
    objc2::MainThreadMarker::new()?;
    let edge = (16 * scale) as f64;
    let destination = CGRect::new(CGPoint::ZERO, CGSize::new(edge, edge));
    let mut proposed = destination;
    // SAFETY: AppKit owns the constant. The proposed rectangle is writable
    // through the call and we supply neither a reference context nor hints.
    let icon = unsafe {
        NSImage::imageNamed(NSImageNameFolder)?.CGImageForProposedRect_context_hints(
            &mut proposed,
            None,
            None,
        )?
    };
    symbol_bitmap(16 * scale, |canvas| {
        CGContext::draw_image(Some(canvas), destination, Some(&icon));
    })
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
