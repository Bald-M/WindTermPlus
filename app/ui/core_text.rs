//! Native, half-pixel-positioned Roboto Mono for macOS. Layout, selection,
//! accessibility, fallback fonts and the IME remain owned by egui.
use eframe::egui::{
    self, Color32, ColorImage, Mesh, Rect, Shape, TextureHandle, TextureOptions,
    epaint::{ImageDelta, TextShape},
    pos2, vec2,
};
use objc2_core_foundation::{CFData, CFRetained, CGPoint};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColor, CGColorSpace, CGContext, CGDataProvider, CGFont,
    CGImageAlphaInfo, CGImageByteOrderInfo, kCGColorBlack, kCGColorSpaceSRGB,
};
use objc2_core_text::CTFont;
use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{NonNull, null},
};

// 97 glyphs at two phases, under the 2048-pixel limit even at 32 pt on a
// Retina display or with all eight dialog inks.
const COLS: usize = 30;
const ROWS: usize = 7;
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
// The text of the dark and light terminals, and its time stamps.
const TERMINAL_TINTS: [Color32; 4] = [
    Color32::WHITE,
    Color32::from_rgb(248, 248, 242),
    Color32::from_gray(51),
    Color32::from_gray(128),
];
fn tints(face: Face, px: usize) -> &'static [Color32] {
    // Large sizes do not need the extra dialog variants.
    match (face.terminal, px) {
        (true, ..=48) => &TERMINAL_TINTS,
        (false, ..=24) => &TINTS,
        (false, 25..=26) => &TINTS[..6],
        _ => &TINTS[..2],
    }
}
// The terminal of WindTerm has its own release of Roboto Mono, with other outlines.
const TERMINAL_FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoMono-Terminal.ttf");
const FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoMono-Regular.ttf");
const LIGATURE_FONT: &[u8] = include_bytes!("../../assets/fonts/RobotoMono-Ligatures.ttf");

// In glyph order, after the letters Core Text aligns small sizes with and the
// punctuation WindTerm's release of the font draws differently. The font
// substitutes them from last to first over the whole run, so "*//" keeps its
// asterisk.
const FIRST_LIGATURE: u16 = 27;
const LIGATURES: [&str; 37] = [
    "<-", "->", "<>", "=>", "?=", "!=", "==", "<=", ">=", "::", "??", "!!", "--", "/*", "*/", "//",
    "||", "|=", "^=", "~=", "=~", "~>", "<<", ">>", "<--", "-->", "<->", "==>", "<==", "===",
    "!==", "---", "/**", "///", "||=", "~~>", "<!--",
];

// Clipped labels and the log size field should retain the same typeface.
fn glyph_index(ch: char) -> Option<usize> {
    match ch {
        ' '..='~' => Some(ch as usize - 32),
        '…' => Some(95),
        '∞' => Some(96),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Face {
    size: f32,
    terminal: bool,
}

/// A face in a form that can be hashed.
type FaceKey = (u32, bool);

impl Face {
    const UI: Self = Self {
        size: 12.,
        terminal: false,
    };

    fn new(font: &egui::FontId) -> Self {
        Self {
            size: font.size,
            terminal: font.family == super::theme::terminal_family(),
        }
    }

    fn load(self) -> Option<CFRetained<CTFont>> {
        load_font(if self.terminal { TERMINAL_FONT } else { FONT }, self.size)
    }

    fn key(self) -> FaceKey {
        (self.size.to_bits(), self.terminal)
    }

    fn advance(self, ch: char) -> f32 {
        if self.terminal {
            super::theme::advance(1229., self.size)
        } else {
            super::theme::glyph_advance(ch, self.size)
        }
    }
}

fn load_font(data: &[u8], size: f32) -> Option<CFRetained<CTFont>> {
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(data)))?;
    let face = CGFont::with_data_provider(&provider)?;
    // SAFETY: The face is retained and no transform is passed.
    Some(unsafe { CTFont::with_graphics_font(&face, size.into(), null(), None) })
}

// Two samples per glyph. Padding leaves room for descenders and overhangs.
// Like Qt, scale the drawing and not the font: Core Text rounds the outlines
// at the nominal size, which shows in the curves.
fn rasterize(face: Face, scale: f32, dark: bool) -> Option<ColorImage> {
    let px = (face.size * scale).ceil() as usize;
    let scale = f64::from(scale);
    let font = face.load()?;
    let cell_height = px * 3 / 2;
    let (width, height) = (px * COLS, cell_height * ROWS);
    let bgra = glyph_bitmap(width, height, |bitmap| {
        CGContext::scale_ctm(Some(bitmap), scale, scale);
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
                    (x as f64 + phase as f64 * 0.5) / scale,
                    (height - baseline) as f64 / scale,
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
    let mut pixels = Vec::with_capacity(width * height * tints(face, px).len());
    for &tint in tints(face, px) {
        let ramp = ramp(tint, dark);
        pixels.extend(
            bgra.as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| ramp[255 - pixel[0] as usize]),
        );
    }
    Some(ColorImage::new(
        [width, height * tints(face, px).len()],
        pixels,
    ))
}

// Pre-multiply the standard UI inks before compositing. Rounding each
// component to 8 bits here keeps subpixel edges consistent with Core Text.
fn ramp(tint: Color32, dark: bool) -> [Color32; 256] {
    let paper = super::theme::Palette::new(false);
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
    std::array::from_fn(|alpha| {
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
    })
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

// Light active rows and hover-only rows need separate ink. The latter
// rounds differently from the protocol tabs even at the same text color.
fn row_ramp(hovered: bool) -> [Color32; 256] {
    let paper = super::theme::Palette::new(false);
    std::array::from_fn(|a| {
        let a = a as u8;
        if !hovered {
            return paper.tree_ink().gamma_multiply_u8(a);
        }
        let delta = super::theme::blend_excess(paper.selected, a);
        let v = paper.text.gamma_multiply_u8(a).r() - delta;
        Color32::from_rgba_premultiplied(v, v, v, a - delta)
    })
}

// Extra planes in the main 2× atlas would exceed its 2048-pixel limit.
fn row_inks(alpha: &[u8], px: usize) -> ColorImage {
    let pixels = [false, true]
        .map(row_ramp)
        .iter()
        .flat_map(|ramp| alpha.iter().map(|&a| ramp[a as usize]))
        .collect();
    ColorImage::new([px * COLS, ROWS * (px * 3 / 2) * 2], pixels)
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
        || !join(&label.chars().collect::<Vec<_>>()).is_empty()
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

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Glyph {
    /// A slot of the prepared atlas.
    Ascii(usize),
    /// An index into LIGATURES.
    Ligature(usize),
    /// Accents and CJK text, drawn with the font the system falls back to.
    Other(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Tone {
    Ink(usize),
    Row(bool),
    /// Selected text in a field.
    Selected,
}

/// Qt applies the 85% ink to the coverage first, rounding to 8 bits.
fn selected_ramp() -> [Color32; 256] {
    std::array::from_fn(|a| super::line_edit::SELECTED_INK.gamma_multiply_u8(a as u8))
}

/// Glyphs with their origins, and the position before every character.
type Run = (Vec<(Glyph, f32)>, Vec<f32>);

/// Shape a run in points. Returns each glyph with its origin, and the
/// position before every character followed by the total advance.
fn shape(
    text: &[char],
    face: Face,
    ligatures: bool,
    mut other: impl FnMut(char) -> Option<f32>,
) -> Option<Run> {
    let joined = if ligatures { join(text) } else { Vec::new() };
    let mut stops = Vec::with_capacity(text.len() + 1);
    let mut glyphs = Vec::with_capacity(text.len());
    let mut pen = 0.;
    for (i, &ch) in text.iter().enumerate() {
        stops.push(pen);
        let (glyph, advance) = match joined.get(i) {
            Some(Joined::Blank) => (None, super::theme::advance(1229., face.size)),
            Some(Joined::Glyph(id)) => (
                Some(Glyph::Ligature(*id)),
                super::theme::advance(1228., face.size),
            ),
            _ => match glyph_index(ch) {
                Some(slot) => ((ch != ' ').then_some(Glyph::Ascii(slot)), face.advance(ch)),
                None => (Some(Glyph::Other(ch)), other(ch)?),
            },
        };
        glyphs.extend(glyph.map(|glyph| (glyph, pen)));
        pen += advance;
    }
    stops.push(pen);
    Some((glyphs, stops))
}

#[derive(Clone, Copy, PartialEq)]
enum Joined {
    Plain,
    Blank,
    Glyph(usize),
}

// All but the last character of a ligature become blanks. The outline is
// anchored on the last character and reaches back over them.
fn join(text: &[char]) -> Vec<Joined> {
    let candidate = |ch: &char| "!*-/:<=>?^|~".contains(*ch);
    if !text.windows(2).any(|pair| pair.iter().all(candidate)) {
        return Vec::new();
    }
    let mut joined = vec![Joined::Plain; text.len()];
    for (id, name) in LIGATURES.iter().enumerate().rev() {
        let mut at = 0;
        while at + name.len() <= text.len() {
            let run = at..at + name.len();
            if name.chars().eq(text[run.clone()].iter().copied())
                && joined[run.clone()].iter().all(|&j| j == Joined::Plain)
            {
                joined[run.clone()].fill(Joined::Blank);
                joined[run.end - 1] = Joined::Glyph(id);
                at = run.end;
            } else {
                at += 1;
            }
        }
    }
    joined
}

/// Scripts with one glyph per character and no reordering. Combining marks,
/// joining scripts and emoji stay with egui.
fn stands_alone(ch: char) -> bool {
    matches!(ch,
        '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{24f}' | '\u{370}'..='\u{482}' | '\u{48a}'..='\u{52f}'
        | '\u{1e00}'..='\u{1eff}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205e}'
        | '\u{20a0}'..='\u{20bf}' | '\u{2100}'..='\u{27bf}' | '\u{2e80}'..='\u{3029}'
        | '\u{3030}'..='\u{3098}' | '\u{309b}'..='\u{312f}' | '\u{31a0}'..='\u{31ff}'
        | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}' | '\u{ff01}'..='\u{ffee}' | '\u{20000}'..='\u{323af}')
}

type Fonts = Vec<CFRetained<CTFont>>;

// Qt completes Roboto Mono with the system font and its cascade, in the order
// of the user's languages.
fn load_fallbacks(face: Face) -> Option<Fonts> {
    use objc2_core_foundation::{CFArray, CFLocale};
    use objc2_core_text::{CTFontDescriptor, CTFontUIFontType};
    let size = face.size;
    let languages = CFLocale::preferred_languages();
    // SAFETY: The list holds font descriptors, and no transform is passed.
    unsafe {
        let system = CTFont::new_ui_font_for_language(CTFontUIFontType::System, size.into(), None)?;
        let cascade = system.default_cascade_list_for_languages(languages.as_deref())?;
        let cascade: CFRetained<CFArray<CTFontDescriptor>> = CFRetained::cast_unchecked(cascade);
        let mut fonts = vec![face.load()?, system];
        if !face.terminal {
            fonts.insert(0, load_font(LIGATURE_FONT, size)?);
        }
        fonts.extend(
            cascade
                .iter()
                .map(|font| CTFont::with_font_descriptor(&font, size.into(), null())),
        );
        Some(fonts)
    }
}

fn other_glyph(ch: char, face: Face) -> Option<(CFRetained<CTFont>, u16, f32)> {
    use objc2_core_text::CTFontOrientation;
    thread_local! {
        static FONTS: RefCell<HashMap<FaceKey, Option<Fonts>>> = RefCell::default();
    }
    if !stands_alone(ch) {
        return None;
    }
    let mut codes = [0; 2];
    let count = ch.encode_utf16(&mut codes).len() as isize;
    let mut glyphs = [0; 2];
    let font = FONTS.with_borrow_mut(|fonts| {
        let fonts = fonts
            .entry(face.key())
            .or_insert_with(|| load_fallbacks(face));
        // SAFETY: Both arrays have room for the one or two UTF-16 code units.
        let covers = |font: &&CFRetained<CTFont>| unsafe {
            font.glyphs_for_characters(
                NonNull::from(&mut codes).cast(),
                NonNull::from(&mut glyphs).cast(),
                count,
            )
        };
        fonts.as_ref()?.iter().find(covers).cloned()
    })?;
    // SAFETY: The retained font is valid, and the one glyph stays live.
    let (name, advance) = unsafe {
        (
            font.post_script_name(),
            font.advances_for_glyphs(
                CTFontOrientation::Default,
                NonNull::from(&mut glyphs).cast(),
                std::ptr::null_mut(),
                1,
            ),
        )
    };
    let name = name.to_string();
    if name.contains("Emoji") || name == "LastResort" {
        return None;
    }
    Some((font, glyphs[0], (advance * 64.).floor() as f32 / 64.))
}

/// Box-drawing characters fill the line and rise above the prepared cells.
fn page_baseline(px: usize) -> usize {
    px * 5 / 4
}

type GlyphKey = (Glyph, usize, Tone);

/// Glyphs outside the prepared atlas, drawn the first time they appear.
struct Page {
    texture: TextureHandle,
    side: usize,
    next: [usize; 2],
    row: usize,
    cells: HashMap<(GlyphKey, FaceKey), Cell>,
}

#[derive(Clone, Copy)]
struct Cell {
    at: [usize; 2],
    size: [usize; 2],
    /// Distance from the left edge to the glyph's origin.
    inset: usize,
}

impl Page {
    fn new(ctx: &egui::Context, side: usize) -> Self {
        let blank = ColorImage::filled([side; 2], Color32::TRANSPARENT);
        Self {
            texture: ctx.load_texture("Roboto Mono extras", blank, TextureOptions::NEAREST),
            side,
            next: [0; 2],
            row: 0,
            cells: HashMap::new(),
        }
    }

    fn crowded(&self) -> bool {
        self.next[1] > self.side * 3 / 4
    }

    fn cell(
        &mut self,
        glyph: GlyphKey,
        face: Face,
        scale: f32,
        dark: bool,
        updates: &mut egui::TexturesDelta,
    ) -> Option<Cell> {
        let key = (glyph, face.key());
        if let Some(cell) = self.cells.get(&key) {
            return Some(*cell);
        }
        let (glyph, phase, tone) = glyph;
        let size = face.size;
        let px = (size * scale).ceil() as usize;
        let (font, mut id, inset, width) = match glyph {
            Glyph::Ligature(index) => {
                let inset = (LIGATURES[index].len() - 1) * px * 3 / 5 + 2;
                let id = FIRST_LIGATURE + index as u16;
                (load_font(LIGATURE_FONT, size)?, id, inset, inset + px)
            }
            Glyph::Other(ch) => {
                let (font, id, advance) = other_glyph(ch, face)?;
                let inset = px / 4;
                let advance = (advance * scale).ceil() as usize;
                (font, id, inset, 2 * inset + advance + 1)
            }
            Glyph::Ascii(slot) => {
                let font = face.load()?;
                let mut code = match slot {
                    95 => '…' as u16,
                    96 => '∞' as u16,
                    _ => slot as u16 + 32,
                };
                let mut id = 0;
                // SAFETY: Both non-null pointers refer to one initialized element.
                unsafe {
                    font.glyphs_for_characters(NonNull::from(&mut code), NonNull::from(&mut id), 1)
                };
                (font, id, px / 6, px)
            }
        };
        let scale = f64::from(scale);
        let height = px * 2;
        if self.next[0] + width > self.side {
            self.next = [0, self.next[1] + self.row];
            self.row = 0;
        }
        if width > self.side || self.next[1] + height > self.side {
            return None;
        }
        let bgra = glyph_bitmap(width, height, |bitmap| {
            CGContext::scale_ctm(Some(bitmap), scale, scale);
            CGContext::set_text_position(
                Some(bitmap),
                (inset as f64 + phase as f64 * 0.5) / scale,
                (height - page_baseline(px)) as f64 / scale,
            );
            let mut origin = CGPoint::ZERO;
            // SAFETY: The one glyph and position stay live for this call.
            unsafe {
                font.draw_glyphs(
                    NonNull::from(&mut id),
                    NonNull::from(&mut origin),
                    1,
                    bitmap,
                )
            };
            Some(())
        })?;
        let ramp = match tone {
            Tone::Ink(tone) => ramp(tints(face, px)[tone], dark),
            Tone::Row(hovered) => row_ramp(hovered),
            Tone::Selected => selected_ramp(),
        };
        let pixels = bgra.as_chunks::<4>().0;
        let pixels = pixels.iter().map(|p| ramp[255 - p[0] as usize]).collect();
        let cell = Cell {
            at: self.next,
            size: [width, height],
            inset,
        };
        updates.set.push((
            self.texture.id(),
            ImageDelta::partial(
                cell.at,
                ColorImage::new(cell.size, pixels),
                TextureOptions::NEAREST,
            ),
        ));
        self.next[0] += width;
        self.row = self.row.max(height);
        self.cells.insert(key, cell);
        Some(cell)
    }
}

#[derive(Default)]
pub(super) struct NativeText {
    scale: f32,
    dark: bool,
    pub(super) terminal_size: f32,
    atlases: Vec<(Face, Option<TextureHandle>)>,
    label_alpha: Vec<u8>,
    highlight: Option<TextureHandle>,
    page: Option<Page>,
    advances: HashMap<(char, FaceKey), Option<f32>>,
}

impl NativeText {
    pub(super) fn button_mask(&self, label: &str, height: usize, width: usize) -> Option<Vec<u8>> {
        if height as f32 != self.scale * 24. {
            return None;
        }
        centered_mask(&self.label_alpha, label, height, width)
    }

    /// Caret positions in points for a field drawn with these glyphs.
    pub(super) fn stops(&mut self, galley: &egui::Galley) -> Option<Vec<f32>> {
        self.page.as_ref()?;
        let font = &galley.job.sections.first()?.format.font_id;
        let shaped = font.family == egui::FontFamily::Proportional;
        let face = Face::new(font);
        let text: Vec<char> = galley.rows[0].glyphs.iter().map(|g| g.chr).collect();
        let advances = &mut self.advances;
        let other = |ch| other_advance(advances, ch, face);
        shape(&text, face, shaped, other).map(|(_, stops)| stops)
    }

    fn glyphs(&mut self, t: &TextShape, updates: &mut egui::TexturesDelta) -> Option<Shape> {
        let [section] = t.galley.job.sections.as_slice() else {
            return None;
        };
        let format = &section.format;
        let face = Face::new(&format.font_id);
        let size = face.size;
        let px = (size * self.scale).ceil() as usize;
        let atlas = self.atlases.iter().find(|(n, _)| *n == face)?.1.as_ref()?;
        if t.angle != 0.
            || t.opacity_factor != 1.
            || !t.underline.is_empty()
            || !format.underline.is_empty()
            || !format.strikethrough.is_empty()
            || format.background != Color32::TRANSPARENT
            || format.italics
            || format.extra_letter_spacing != 0.
            || section.leading_space != 0.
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
        // Each run of the same ink selects a prepared plane, or tints white.
        let plane = |color: Color32| {
            if color == super::line_edit::SELECTED_INK {
                return (atlas.id(), Tone::Selected, 1, Color32::WHITE);
            }
            if uncolored
                && size == 12.
                && (color == paper.tree_ink() || color == paper.text)
                && let Some(highlight) = &self.highlight
            {
                let hovered = color == paper.text;
                return (highlight.id(), Tone::Row(hovered), 2, Color32::WHITE);
            }
            let tints = tints(face, px);
            let tone = tints.iter().position(|&v| color == v).unwrap_or(0);
            let color = if tone != 0 { Color32::WHITE } else { color };
            (atlas.id(), Tone::Ink(tone), tints.len(), color)
        };
        let page = self.page.as_mut()?;
        let advances = &mut self.advances;
        let mut shapes = Vec::new();
        let mut marks = Vec::new();
        let mut prepared = Mesh::with_texture(atlas.id());
        let mut extra = Mesh::with_texture(page.texture.id());
        for row in &t.galley.rows {
            let mesh = &row.visuals.mesh;
            let range = row.visuals.glyph_vertex_range.clone();
            // Only a selection adds vertices to a plain row.
            let (selection, mark) = match mesh.vertices.get(range.end..)? {
                _ if range.start != 0 => return None,
                [] => (None, Color32::TRANSPARENT),
                [a, _, _, b] => (Some(Rect::from_min_max(a.pos, b.pos)), a.color),
                _ => return None,
            };
            let text: Vec<char> = row.glyphs.iter().map(|g| g.chr).collect();
            let shaped = format.font_id.family == egui::FontFamily::Proportional;
            let (glyphs, stops) =
                shape(&text, face, shaped, |ch| other_advance(advances, ch, face))?;
            let origin = (t.pos.x + row.pos.x) * self.scale;
            let left = origin.floor();
            let middle = t.pos.y + row.pos.y + row.size.y * 0.5;
            let baseline = ((middle + size * 0.375) * self.scale).round();
            let mut spans = vec![(f32::NEG_INFINITY, f32::INFINITY, color)];
            if let Some(selection) = selection {
                // Find the characters covered by egui's own positions, then
                // place the edges where the native run puts them. Qt widens
                // the highlight to whole points.
                let edge = |x: f32| {
                    let i = row.glyphs.partition_point(|g| g.pos.x < x - 0.01);
                    let past = (x - row.size.x).max(0.);
                    t.pos.x + row.pos.x + stops[i] + past
                };
                let from = edge(selection.left()).floor() * self.scale;
                let to = edge(selection.right()).ceil() * self.scale;
                let ink = mesh.vertices[range]
                    .iter()
                    .map(|v| v.color)
                    .find(|&c| c != format.color)
                    .unwrap_or(color);
                spans = vec![
                    (f32::NEG_INFINITY, from, color),
                    (from, to, ink),
                    (to, f32::INFINITY, color),
                ];
                let height = if t.galley.rows.len() == 1 {
                    super::theme::line_height(size)
                } else {
                    row.size.y
                };
                let top = ((middle - height * 0.5) * self.scale).round();
                let bottom = ((middle + height * 0.5) * self.scale).round();
                marks.push(Shape::rect_filled(
                    Rect::from_min_max(pos2(from, top), pos2(to, bottom)) / self.scale,
                    0.,
                    mark,
                ));
            }
            // Round the drawing position, never the pen itself. Terminal cells
            // have independent origins supplied by the fixed column grid.
            for (glyph, pen) in glyphs {
                let phase = ((origin - left + pen * self.scale) * 2.).floor() as usize;
                for &(from, to, color) in &spans {
                    let (texture, tone, planes, tint) = plane(color);
                    let prepared_plane = match tone {
                        Tone::Ink(tone) => Some(tone),
                        Tone::Row(hovered) => Some(usize::from(hovered)),
                        Tone::Selected => None,
                    };
                    let (mesh, corner, size, inset, above, sheet) = if let Glyph::Ascii(index) =
                        glyph
                        && let Some(plane) = prepared_plane
                    {
                        let slot = index * 2 + phase % 2;
                        prepared.texture_id = texture;
                        let cell = [px, px * 3 / 2];
                        (
                            &mut prepared,
                            [slot % COLS * px, (slot / COLS + plane * ROWS) * cell[1]],
                            cell,
                            px / 6,
                            px,
                            vec2((COLS * px) as f32, (ROWS * planes * cell[1]) as f32),
                        )
                    } else {
                        let cell = page.cell(
                            (glyph, phase % 2, tone),
                            face,
                            self.scale,
                            self.dark,
                            updates,
                        )?;
                        let sheet = egui::Vec2::splat(page.side as f32);
                        (
                            &mut extra,
                            cell.at,
                            cell.size,
                            cell.inset,
                            page_baseline(px),
                            sheet,
                        )
                    };
                    let x = left + (phase / 2) as f32 - inset as f32;
                    let (from, to) = (from.max(x), to.min(x + size[0] as f32));
                    if from >= to {
                        continue;
                    }
                    let y = baseline - above as f32;
                    let place = |x: f32, y: f32| pos2(x, y);
                    let offset = vec2(corner[0] as f32 - x, corner[1] as f32 - y);
                    let quad = Rect::from_min_max(place(from, y), place(to, y + size[1] as f32));
                    let source = quad.translate(offset);
                    mesh.add_rect_with_uv(
                        quad / self.scale,
                        Rect::from_min_max(
                            (source.min.to_vec2() / sheet).to_pos2(),
                            (source.max.to_vec2() / sheet).to_pos2(),
                        ),
                        tint,
                    );
                }
            }
        }
        shapes.append(&mut marks);
        for mesh in [prepared, extra] {
            if !mesh.is_empty() {
                shapes.push(Shape::Mesh(mesh.into()));
            }
        }
        Some(if shapes.len() == 1 {
            shapes.remove(0)
        } else {
            Shape::Vec(shapes)
        })
    }
}

fn other_advance(
    advances: &mut HashMap<(char, FaceKey), Option<f32>>,
    ch: char,
    face: Face,
) -> Option<f32> {
    *advances
        .entry((ch, face.key()))
        .or_insert_with(|| other_glyph(ch, face).map(|(_, _, advance)| advance))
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
            self.page = None;
        }
        if ctx.input(|i| i.viewport().native_pixels_per_point.is_none()) {
            self.atlases.clear();
            self.highlight = None;
            self.page = None;
            return;
        }
        // Start over before the page fills up. Everything on screen is
        // drawn again below, so no visible glyph can refer to the old page.
        match &self.page {
            None => self.page = Some(Page::new(ctx, 1024)),
            Some(page) if page.crowded() => self.page = Some(Page::new(ctx, 2048)),
            Some(_) => {}
        }
        let face = |size, terminal| Face { size, terminal };
        let faces = [
            Face::UI,
            face(13., false),
            // The Sender keeps the default size of the terminal.
            face(13., true),
            face(self.terminal_size, true),
        ];
        self.atlases.retain(|(n, _)| faces.contains(n));
        for face in faces {
            let size = face.size;
            if (8. ..=64.).contains(&(size * self.scale))
                && !self.atlases.iter().any(|(n, _)| *n == face)
            {
                let texture = rasterize(face, self.scale, dark).map(|pixels| {
                    if face == Face::UI {
                        let px = (size * self.scale).ceil() as usize;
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
                self.atlases.push((face, texture));
            }
        }
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        if self.atlases.is_empty() {
            return;
        }
        for clipped in &mut output.shapes {
            if let Shape::Text(t) = &clipped.shape
                && let Some(shape) = self.glyphs(t, &mut output.textures_delta)
            {
                clipped.shape = shape;
            }
        }
    }
}

#[test]
fn colored_labels_preblend_over_either_sheet_without_changing_the_glyph() {
    let orange = Color32::from_rgb(255, 140, 0);
    for px in [12, 24] {
        let image = rasterize(Face::UI, px as f32 / 12., false).unwrap();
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
fn the_log_size_and_elided_labels_have_their_own_glyphs() {
    let pixels = rasterize(Face::UI, 2., false).unwrap();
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
        let glyphs = rasterize(Face::UI, px as f32 / 12., false).unwrap();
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
        let image = rasterize(Face::UI, 2., dark).unwrap();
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
        let image = rasterize(Face::UI, px as f32 / 12., false).unwrap();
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
    let image = rasterize(Face::UI, 2., false).unwrap();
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
    let atlas = rasterize(Face::UI, 2., true).unwrap();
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

#[test]
fn ligatures_join_from_the_last_rule_to_the_first() {
    let joined = |text: &str| -> Vec<&str> {
        join(&text.chars().collect::<Vec<_>>())
            .into_iter()
            .filter_map(|j| match j {
                Joined::Glyph(id) => Some(LIGATURES[id]),
                _ => None,
            })
            .collect()
    };
    assert_eq!(joined("https://a--b"), ["//", "--"]);
    assert_eq!(joined("drwx-----"), ["---", "--"]);
    assert_eq!(joined("*//"), ["//"]);
    assert!(joined("a-b/c:d ... __ &&").is_empty());
}

#[test]
fn every_ligature_has_its_glyph_in_the_bundled_font() {
    let font = load_font(LIGATURE_FONT, 12.).unwrap();
    // SAFETY: The font is live for both calls.
    unsafe {
        assert_eq!(
            font.glyph_count(),
            (usize::from(FIRST_LIGATURE) + LIGATURES.len()) as isize
        );
        let graphics = font.graphics_font(std::ptr::null_mut());
        for (id, _) in LIGATURES.iter().enumerate() {
            let name = CGFont::glyph_name_for_glyph(Some(&graphics), FIRST_LIGATURE + id as u16);
            assert_eq!(name.unwrap().to_string(), format!("lig.{}", id + 1));
        }
    }
}

#[test]
fn fields_and_the_terminal_draw_no_ligatures() {
    let text: Vec<char> = "a//b".chars().collect();
    let count = |ligatures| shape(&text, Face::UI, ligatures, |_| None).unwrap().0.len();
    assert_eq!([count(true), count(false)], [3, 4]);
}

#[test]
fn the_terminal_has_its_own_outlines_and_box_drawing() {
    let terminal = Face {
        size: 13.,
        terminal: true,
    };
    let interface = Face {
        terminal: false,
        ..terminal
    };
    let draw = |face| rasterize(face, 2., false).unwrap().pixels;
    // The two faces prepare a different number of inks. The first is white.
    let plane = COLS * ROWS * 26 * 39;
    assert_ne!(draw(terminal)[..plane], draw(interface)[..plane]);
    // A fallback font would not fit the column.
    let (_, _, advance) = other_glyph('│', terminal).unwrap();
    assert_eq!(advance, terminal.advance('M'));
}

#[test]
fn fallback_covers_chinese_but_leaves_emoji_and_marks_to_egui() {
    assert!(other_glyph('中', Face::UI).is_some());
    assert!(other_glyph('é', Face::UI).is_some());
    assert!(other_glyph('\u{301}', Face::UI).is_none());
    assert!(other_glyph('🔒', Face::UI).is_none());
}
