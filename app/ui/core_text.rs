//! Native Roboto Mono for macOS, positioned like Qt does it. Layout, selection,
//! accessibility and the IME remain owned by egui.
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
    sync::Arc,
};

// 97 glyphs at every phase, under the 2048-pixel limit even at 32 pt on a
// Retina display or with all eight dialog inks.
const COLS: usize = 30;
fn rows(phases: usize) -> usize {
    (97 * phases).div_ceil(COLS)
}

/// Core Graphics draws glyphs of `px` pixels at steps of 3% of their size,
/// so small text has more distinct positions inside a pixel.
fn phases(px: f32) -> usize {
    (100. / (3. * px)).ceil().clamp(1., 5.) as usize
}

/// The pixel and phase to draw a glyph at. Qt counts the phases when it first
/// draws a font and rounds down to them ever after, also on other displays:
/// `steps` is that count and `phases` the one of the current size.
fn snap(x: f32, steps: usize, phases: usize) -> (usize, usize) {
    // Positions are 26.6 fixed-point numbers.
    let x = (x * 64. + 0.01) as usize;
    let phase = x % 64 / (64 / steps) * phases / steps;
    (x / 64 + phase / phases, phase % phases)
}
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
// Named after Roboto Mono by the themes of WindTerm, for the interface and the terminal.
const SYMBOL_FONT: &[u8] = include_bytes!("../../assets/fonts/FiraCode-Symbols.ttf");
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

    fn new(font: &egui::FontId) -> Option<Self> {
        // Only Roboto Mono has a native atlas. Keep egui's glyphs and
        // caret positions for other named families.
        let terminal = font.family == crate::TerminalFont::RobotoMono.family();
        if !terminal && matches!(font.family, egui::FontFamily::Name(_)) {
            return None;
        }
        Some(Self {
            size: font.size,
            terminal,
        })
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

/// A position well inside the step that Core Graphics rounds down.
fn middle(phase: usize, phases: usize) -> f64 {
    (phase as f64 + 0.5) / phases as f64
}

fn load_font(data: &[u8], size: f32) -> Option<CFRetained<CTFont>> {
    let provider = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(data)))?;
    let face = CGFont::with_data_provider(&provider)?;
    // SAFETY: The face is retained and no transform is passed.
    Some(unsafe { CTFont::with_graphics_font(&face, size.into(), null(), None) })
}

// One sample per phase. Padding leaves room for descenders and overhangs.
// Like Qt, scale the drawing and not the font: Core Text rounds the outlines
// at the nominal size, which shows in the curves.
fn rasterize(face: Face, scale: f32, dark: bool) -> Option<ColorImage> {
    let px = (face.size * scale).ceil() as usize;
    let scale = f64::from(scale);
    let font = face.load()?;
    let cell_height = px * 3 / 2;
    let phases = phases(face.size * scale as f32);
    let (width, height) = (px * COLS, cell_height * rows(phases));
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
            for phase in 0..phases {
                let index = glyph_index(ch)? * phases + phase;
                let x = index % COLS * px + px / 6;
                let baseline = index / COLS * cell_height + px;
                CGContext::set_text_position(
                    Some(bitmap),
                    (x as f64 + middle(phase, phases)) / scale,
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
    let planes = tints(Face::UI, px).len();
    atlas.pixels[..atlas.pixels.len() / planes]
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
    ColorImage::new([px * COLS, alpha.len() / (px * COLS) * 2], pixels)
}

fn centered_mask(
    alpha: &[u8],
    label: &str,
    height: usize,
    width: usize,
    steps: usize,
) -> Option<Vec<u8>> {
    if !matches!(height, 24 | 48) {
        return None;
    }
    let shortcut = label.starts_with('&');
    let label = label.strip_prefix('&').unwrap_or(label);
    let px = height / 2;
    let cell_height = px * 3 / 2;
    let scale = px as f32 / 12.;
    let phases = phases(px as f32);
    let start = (width as f32 - super::theme::ui_width(label) * scale) / 2.;
    if !label.is_ascii()
        || label.is_empty()
        || label.contains('&')
        || !join(&label.chars().collect::<Vec<_>>()).is_empty()
        || start < (px / 6) as f32
        || alpha.len() != COLS * px * cell_height * rows(phases)
    {
        return None;
    }
    let mut result = vec![0; width * height];
    let top = (px as f32 * 0.375).round() as usize;
    let mut x = start;
    for (i, ch) in label.chars().enumerate() {
        let (mut at, mut phase) = snap(x, steps, phases);
        if shortcut && i == 0 {
            (at, phase) = (x.floor() as usize, 0);
            let scale = height / 24;
            let x = at / scale * scale;
            let y = 19 * scale;
            result[y * width + x..y * width + x + 7 * scale].fill(if scale == 1 {
                147
            } else {
                255
            });
        }
        x += super::theme::glyph_advance(ch, 12.) * scale;
        let slot = glyph_index(ch)? * phases + phase;
        let left = at - px / 6;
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

#[derive(Clone, PartialEq, Eq, Hash)]
enum Glyph {
    /// A slot of the prepared atlas.
    Ascii(usize),
    /// An index into LIGATURES.
    Ligature(usize),
    /// Accents and CJK text, drawn with the font the system falls back to.
    Other(char),
    /// Emoji, combining marks and joining scripts, shaped by Core Text.
    Run(Arc<str>, bool),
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
fn shape(text: &[char], face: Face, ligatures: bool, advances: &mut Advances) -> Option<Run> {
    let joined = if ligatures { join(text) } else { Vec::new() };
    let mut stops = Vec::with_capacity(text.len() + 1);
    let mut glyphs = Vec::with_capacity(text.len());
    let mut pen = 0.;
    let mut i = 0;
    while let Some(&ch) = text.get(i) {
        let end = run_end(text, i, |ch| advances.plain(ch, face));
        if end > i {
            let run: String = text[i..end].iter().collect();
            let composed = compose(&run);
            if composed.chars().all(|ch| advances.plain(ch, face)) {
                // Spread the original characters over the composed ones.
                let start = glyphs.len();
                let mut edges = vec![pen];
                for ch in composed.chars() {
                    let glyph = glyph_index(ch).map_or(Glyph::Other(ch), Glyph::Ascii);
                    glyphs.push((glyph, pen));
                    pen += match glyph_index(ch) {
                        Some(_) => face.advance(ch),
                        None => advances.other(ch, face)?,
                    };
                    edges.push(pen);
                }
                let count = glyphs.len() - start;
                stops.extend((0..end - i).map(|n| edges[(n * count).div_ceil(end - i)]));
            } else {
                let (offsets, colored) = advances.run(&run, face)?;
                stops.extend(offsets[..end - i].iter().map(|x| pen + x));
                glyphs.push((Glyph::Run(run.into(), colored), pen));
                pen += offsets[end - i];
            }
            i = end;
            continue;
        }
        stops.push(pen);
        let (glyph, advance) = match joined.get(i) {
            Some(Joined::Blank) => (None, super::theme::advance(1229., face.size)),
            Some(Joined::Glyph(id)) => (
                Some(Glyph::Ligature(*id)),
                super::theme::advance(1228., face.size),
            ),
            _ => match glyph_index(ch) {
                Some(slot) => ((ch != ' ').then_some(Glyph::Ascii(slot)), face.advance(ch)),
                // The original ignores a variation selector it has no use for.
                None if ch == SELECTOR => (None, 0.),
                None => (Some(Glyph::Other(ch)), advances.other(ch, face)?),
            },
        };
        glyphs.extend(glyph.map(|glyph| (glyph, pen)));
        pen += advance;
        i += 1;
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
                && !text.get(run.end).is_some_and(|&ch| is_mark(ch))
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

const SELECTOR: char = '\u{fe0f}';

fn is_mark(ch: char) -> bool {
    matches!(ch, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}'
        | '\u{20d0}'..='\u{20ff}' | '\u{3099}' | '\u{309a}' | '\u{fe20}'..='\u{fe2f}')
}

fn is_picture(ch: char) -> bool {
    matches!(ch, '\u{200d}' | '\u{2300}'..='\u{2bff}' | SELECTOR | '\u{1f000}'..='\u{1faff}'
        | '\u{e0020}'..='\u{e007f}')
}

fn is_right_to_left(ch: char) -> bool {
    matches!(ch, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}

/// Whether an emoji goes on with the next character.
fn joins_picture(text: &[char], next: usize) -> bool {
    let flag = |ch: &char| matches!(ch, '\u{1f1e6}'..='\u{1f1ff}');
    matches!(text[next], '\u{200d}' | SELECTOR | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}')
        || text[next - 1] == '\u{200d}'
        // Flags are pairs of letters.
        || flag(&text[next]) && text[..next].iter().rev().take_while(|ch| flag(ch)).count() % 2 == 1
}

/// The left and right edge of a character in a shaped row.
fn extent(text: &[char], glyphs: &[(Glyph, f32)], stops: &[f32], i: usize) -> (f32, f32) {
    let backward = |i: usize| text.get(i).is_some_and(|&ch| is_right_to_left(ch));
    let (start, next) = (stops[i], stops[i + 1]);
    if !backward(i) && start <= next {
        // The stop of a backward character is its right edge.
        let run = glyphs.iter().map(|&(_, pen)| pen).find(|&pen| pen > start);
        (start, run.filter(|_| backward(i + 1)).unwrap_or(next))
    } else if backward(i + 1) || text.get(i + 1) == Some(&' ') && backward(i + 2) {
        (next, start)
    } else {
        // The last character ends at the left edge of its run.
        let pens = glyphs.iter().map(|&(_, pen)| pen);
        (
            pens.take_while(|&pen| pen < start).last().unwrap_or(0.),
            start,
        )
    }
}

/// The end of the characters to shape together from `start` on, or `start`
/// for a character that has a glyph of its own.
fn run_end(text: &[char], start: usize, mut plain: impl FnMut(char) -> bool) -> usize {
    let first = text[start];
    let marks = |mut end: usize| {
        while text.get(end).is_some_and(|&ch| is_mark(ch)) {
            end += 1;
        }
        end
    };
    if first == SELECTOR || plain(first) {
        let end = marks(start + 1);
        return if end > start + 1 { end } else { start };
    }
    let mut end = start + 1;
    while let Some(&ch) = text.get(end) {
        let spaced = ch == ' '
            && is_right_to_left(text[end - 1])
            && text.get(end + 1).is_some_and(|&ch| is_right_to_left(ch));
        let apart = if is_picture(first) {
            !joins_picture(text, end)
        } else {
            is_picture(ch) || plain(ch)
        };
        if !spaced && apart {
            break;
        }
        end += 1;
    }
    end
}

/// Join letters with their marks where Unicode has one character for both.
fn compose(text: &str) -> String {
    use objc2_core_foundation::{CFMutableString, CFString, CFStringNormalizationForm};
    let source = CFString::from_str(text);
    let Some(result) = CFMutableString::new_copy(None, 0, Some(&source)) else {
        return text.to_owned();
    };
    // SAFETY: The string is live and mutable, and the form is a valid constant.
    unsafe { CFMutableString::normalize(Some(&result), CFStringNormalizationForm::C) };
    result.to_string()
}

fn shape_run(text: &str, size: f32) -> Option<CFRetained<objc2_core_text::CTLine>> {
    use objc2_core_foundation::{CFAttributedString, CFDictionary, CFString};
    use objc2_core_text::{CTFontUIFontType, CTLine, kCTFontAttributeName};
    let text = CFString::from_str(text);
    // SAFETY: Core Text retains the attributed string and its font.
    unsafe {
        let font = CTFont::new_ui_font_for_language(CTFontUIFontType::System, size.into(), None)?;
        let attrs = CFDictionary::from_slices(&[kCTFontAttributeName], &[&*font]);
        let run = CFAttributedString::new(None, Some(&text), Some(attrs.as_opaque()))?;
        Some(CTLine::with_attributed_string(&run))
    }
}

/// Whether a line has colored glyphs, or nothing if a glyph is missing.
fn is_colored(line: &objc2_core_text::CTLine) -> Option<bool> {
    use objc2_core_foundation::{CFArray, CFDictionary, CFString};
    use objc2_core_text::{CTFontSymbolicTraits, CTRun, kCTFontAttributeName};
    let mut colored = false;
    // SAFETY: A line holds runs, and the font attribute of a run is a font.
    unsafe {
        let runs: CFRetained<CFArray<CTRun>> = CFRetained::cast_unchecked(line.glyph_runs());
        for run in runs.iter() {
            let attributes: CFRetained<CFDictionary<CFString, CTFont>> =
                CFRetained::cast_unchecked(run.attributes());
            let font = attributes.get(kCTFontAttributeName)?;
            if font.post_script_name().to_string().contains("LastResort") {
                return None;
            }
            colored |= font
                .symbolic_traits()
                .contains(CTFontSymbolicTraits::TraitColorGlyphs);
        }
    }
    Some(colored)
}

/// Measured offsets of a run and whether it has colors.
type RunMetrics = (Vec<f32>, bool);

/// Widths measured so far, in points.
#[derive(Default)]
struct Advances {
    chars: HashMap<(char, FaceKey), Option<f32>>,
    /// The offset of every character, followed by the width of the run.
    runs: HashMap<(String, u32), Option<RunMetrics>>,
}

impl Advances {
    fn other(&mut self, ch: char, face: Face) -> Option<f32> {
        *self
            .chars
            .entry((ch, face.key()))
            .or_insert_with(|| other_glyph(ch, face).map(|(_, _, advance)| advance))
    }

    fn plain(&mut self, ch: char, face: Face) -> bool {
        glyph_index(ch).is_some() || self.other(ch, face).is_some()
    }

    fn run(&mut self, text: &str, face: Face) -> Option<RunMetrics> {
        // Icons come from a font of egui, which also places control characters.
        let foreign =
            |ch: char| ch.is_control() || matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..);
        if text.contains(foreign) {
            return None;
        }
        // File names pass through here, so do not keep every one of them.
        if self.runs.len() > 1024 {
            self.runs.clear();
        }
        self.runs
            .entry((text.to_owned(), face.size.to_bits()))
            .or_insert_with(|| {
                use std::ptr::null_mut;
                let line = shape_run(text, face.size)?;
                let colored = is_colored(&line)?;
                let mut unit = 0;
                // SAFETY: The line is live, and the optional results are null.
                unsafe {
                    let mut offsets: Vec<f32> = text
                        .chars()
                        .map(|ch| {
                            let x = line.offset_for_string_index(unit, null_mut());
                            unit += ch.len_utf16() as isize;
                            x as f32
                        })
                        .collect();
                    offsets
                        .push(line.typographic_bounds(null_mut(), null_mut(), null_mut()) as f32);
                    Some((offsets, colored))
                }
            })
            .clone()
    }
}

/// Scripts with one glyph per character and no reordering. Combining marks,
/// joining scripts and emoji are shaped as a run.
fn stands_alone(ch: char) -> bool {
    matches!(ch,
        '\u{a0}'..='\u{ac}' | '\u{ae}'..='\u{24f}' | '\u{370}'..='\u{482}' | '\u{48a}'..='\u{52f}'
        | '\u{1e00}'..='\u{1eff}' | '\u{2010}'..='\u{2027}' | '\u{202f}'..='\u{205f}'
        | '\u{2070}'..='\u{20bf}' | '\u{2100}'..='\u{2bff}' | '\u{2e80}'..='\u{3029}'
        | '\u{3030}'..='\u{3098}' | '\u{309b}'..='\u{312f}' | '\u{31a0}'..='\u{31ff}'
        | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}' | '\u{ff01}'..='\u{ffee}' | '\u{20000}'..='\u{323af}')
}

type Fonts = Vec<CFRetained<CTFont>>;

// Qt completes Roboto Mono with Fira Code, then the system font and its cascade,
// in the order of the user's languages.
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
        let mut fonts = vec![face.load()?, load_font(SYMBOL_FONT, size)?, system];
        if !face.terminal {
            fonts.insert(0, load_font(LIGATURE_FONT, size)?);
        }
        // Qt prefers Menlo to this copy of Apple Symbols. The list ends with
        // the font itself.
        fonts.extend(
            cascade
                .iter()
                .map(|font| CTFont::with_font_descriptor(&font, size.into(), null()))
                .filter(|font| font.post_script_name().to_string() != ".AppleSymbolsFB"),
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
        let (glyph, phase, tone) = &key.0;
        let (phase, tone) = (*phase, *tone);
        let size = face.size;
        let px = (size * scale).ceil() as usize;
        if let &Glyph::Run(ref text, picture) = glyph {
            let line = shape_run(text, size)?;
            // SAFETY: The line is live, and the optional results are null.
            let advance = unsafe {
                line.typographic_bounds(
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            let inset = px / 2;
            let width = advance as f32 * scale;
            let end = if picture {
                // The original cuts a color glyph off at its bounds, 1.25 em
                // after the bearing. Each has the same advance.
                let bounds = 1.27875 * size * scale;
                let count = (width / bounds).round().max(1.);
                (width - width / count + bounds).round() as usize
            } else {
                width.ceil() as usize + 1 + inset
            };
            let dims = [inset + end, px * 2];
            if dims[0] > 2048 {
                return None;
            }
            let draw = |bitmap: &CGContext| {
                let zoom = f64::from(scale);
                CGContext::scale_ctm(Some(bitmap), zoom, zoom);
                CGContext::set_text_position(
                    Some(bitmap),
                    (inset as f64 + phase as f64 / phases(size * scale) as f64) / zoom,
                    (dims[1] - page_baseline(px)) as f64 / zoom,
                );
                // SAFETY: The retained line and the bitmap are live.
                unsafe { line.draw(bitmap) };
            };
            let pixels = if picture {
                symbol_bitmap(dims, draw)?.pixels
            } else {
                let bgra = glyph_bitmap(dims[0], dims[1], |bitmap| {
                    draw(bitmap);
                    Some(())
                })?;
                ink(&bgra, face, px, tone, dark)
            };
            return self.place(key, dims, inset, pixels, updates);
        }
        let (font, mut id, inset, width) = match *glyph {
            Glyph::Run(..) => return None,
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
        let bgra = glyph_bitmap(width, height, |bitmap| {
            CGContext::scale_ctm(Some(bitmap), scale, scale);
            CGContext::set_text_position(
                Some(bitmap),
                (inset as f64 + middle(phase, phases(size * scale as f32))) / scale,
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
        let pixels = ink(&bgra, face, px, tone, dark);
        self.place(key, [width, height], inset, pixels, updates)
    }

    fn place(
        &mut self,
        key: (GlyphKey, FaceKey),
        size: [usize; 2],
        inset: usize,
        pixels: Vec<Color32>,
        updates: &mut egui::TexturesDelta,
    ) -> Option<Cell> {
        let [width, height] = size;
        if self.next[0] + width > self.side {
            self.next = [0, self.next[1] + self.row];
            self.row = 0;
        }
        if width > self.side || self.next[1] + height > self.side {
            if width > self.side && self.side < 2048 {
                // Start over with a larger page.
                self.next[1] = self.side;
            }
            return None;
        }
        let cell = Cell {
            at: self.next,
            size,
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

fn ink(bgra: &[u8], face: Face, px: usize, tone: Tone, dark: bool) -> Vec<Color32> {
    let ramp = match tone {
        Tone::Ink(tone) => ramp(tints(face, px)[tone], dark),
        Tone::Row(hovered) => row_ramp(hovered),
        Tone::Selected => selected_ramp(),
    };
    let pixels = bgra.as_chunks::<4>().0;
    pixels.iter().map(|p| ramp[255 - p[0] as usize]).collect()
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
    advances: Advances,
    /// The phases of a font where it was first drawn, by face and shaping.
    steps: HashMap<(FaceKey, bool), usize>,
}

impl NativeText {
    pub(super) fn button_mask(
        &mut self,
        label: &str,
        height: usize,
        width: usize,
    ) -> Option<Vec<u8>> {
        if height as f32 != self.scale * 24. {
            return None;
        }
        let steps = self.steps(Face::UI, true);
        centered_mask(&self.label_alpha, label, height, width, steps)
    }

    fn steps(&mut self, face: Face, shaped: bool) -> usize {
        let count = phases(face.size * self.scale);
        *self.steps.entry((face.key(), shaped)).or_insert(count)
    }

    /// Caret positions in points for a field drawn with these glyphs.
    pub(super) fn stops(&mut self, galley: &egui::Galley) -> Option<Vec<f32>> {
        self.page.as_ref()?;
        let font = &galley.job.sections.first()?.format.font_id;
        let shaped = font.family == egui::FontFamily::Proportional;
        let face = Face::new(font)?;
        let text: Vec<char> = galley.rows[0].glyphs.iter().map(|g| g.chr).collect();
        shape(&text, face, shaped, &mut self.advances).map(|(_, stops)| stops)
    }

    fn glyphs(&mut self, t: &TextShape, updates: &mut egui::TexturesDelta) -> Option<Shape> {
        let [section] = t.galley.job.sections.as_slice() else {
            return None;
        };
        let format = &section.format;
        let face = Face::new(&format.font_id)?;
        let size = face.size;
        let px = (size * self.scale).ceil() as usize;
        let phases = phases(size * self.scale);
        let shaped = format.font_id.family == egui::FontFamily::Proportional;
        let steps = self.steps(face, shaped);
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
        let wrap = &t.galley.job.wrap;
        let wrapped = wrap.max_width.is_finite() && wrap.max_rows != 1;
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
            // The caret of a wrapped text follows the positions of egui.
            let mut plain = |ch| advances.plain(ch, face);
            if wrapped && (0..text.len()).any(|i| run_end(&text, i, &mut plain) > i) {
                return None;
            }
            let (glyphs, stops) = shape(&text, face, shaped, advances)?;
            let origin = (t.pos.x + row.pos.x) * self.scale;
            let left = origin.floor();
            let middle = t.pos.y + row.pos.y + row.size.y * 0.5;
            let baseline = ((middle + size * 0.375) * self.scale).round();
            let mut spans = vec![(f32::NEG_INFINITY, f32::INFINITY, color)];
            if let Some(selection) = selection {
                // Find the characters covered by egui's own positions, then
                // place the edges where the native run puts them. Qt widens
                // the highlight to whole points.
                let index = |x: f32| row.glyphs.partition_point(|g| g.pos.x < x - 0.01);
                let (first, last) = (index(selection.left()), index(selection.right()));
                let (left, right) = (first..last)
                    .map(|i| extent(&text, &glyphs, &stops, i))
                    .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                    .unwrap_or((stops[first], stops[last]));
                let past = (selection.right() - row.size.x).max(0.);
                let origin = t.pos.x + row.pos.x;
                let from = ((origin + left).floor() * self.scale).round();
                let to = ((origin + right + past).ceil() * self.scale).round();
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
                let (at, phase) = snap(origin - left + pen * self.scale, steps, phases);
                for &(from, to, color) in &spans {
                    let (texture, tone, planes, mut tint) = plane(color);
                    if matches!(glyph, Glyph::Run(_, true)) {
                        tint = Color32::from_white_alpha(color.a());
                    }
                    let prepared_plane = match tone {
                        Tone::Ink(tone) => Some(tone),
                        Tone::Row(hovered) => Some(usize::from(hovered)),
                        Tone::Selected => None,
                    };
                    let (mesh, corner, size, inset, above, sheet) = if let Glyph::Ascii(index) =
                        glyph
                        && let Some(plane) = prepared_plane
                    {
                        let slot = index * phases + phase;
                        prepared.texture_id = texture;
                        let cell = [px, px * 3 / 2];
                        (
                            &mut prepared,
                            [
                                slot % COLS * px,
                                (slot / COLS + plane * rows(phases)) * cell[1],
                            ],
                            cell,
                            px / 6,
                            px,
                            vec2((COLS * px) as f32, (rows(phases) * planes * cell[1]) as f32),
                        )
                    } else {
                        let cell = page.cell(
                            (glyph.clone(), phase, tone),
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
                    let x = left + at as f32 - inset as f32;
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
        let plane = image.pixels.len() / 8;
        assert!(image.width() <= 2048 && image.height() <= 2048);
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
            assert!(slot < rows(2) * COLS);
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
        assert_eq!(image.size, [px * COLS, px * 3 * rows(phases(px as f32))]);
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
    let plane = COLS * rows(2) * 24 * 36;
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
        let plane = COLS * rows(phases(px as f32)) * px * (px * 3 / 2);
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
    let plane = COLS * rows(2) * 24 * 36;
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
    let mask = centered_mask(&alpha, "Save", 48, 80, 2).unwrap();
    assert!(mask[..15 * 80].iter().all(|&a| a == 0));
    assert!(mask[15 * 80..16 * 80].iter().any(|&a| a != 0));
    assert!(mask[33 * 80..34 * 80].iter().any(|&a| a != 0));
    assert!(mask[34 * 80..].iter().all(|&a| a == 0));
    assert!(centered_mask(&alpha, "保存", 48, 80, 2).is_none());
    assert!(centered_mask(&alpha, "too wide", 48, 8, 2).is_none());
    let view = centered_mask(&alpha, "&View", 48, 80, 2).unwrap();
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
    symbol_bitmap([24 * scale; 2], |bitmap| {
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
    let image = symbol_bitmap([side; 2], |canvas| {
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

fn symbol_bitmap([width, height]: [usize; 2], draw: impl FnOnce(&CGContext)) -> Option<ColorImage> {
    let mut pixels = vec![0u8; width * height * 4];
    let flags = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    {
        // SAFETY: The context uses a valid sRGB color space and a four-byte
        // BGRA backing store. Release the context before reading the pixels.
        let bitmap = unsafe {
            let space = CGColorSpace::with_name(Some(kCGColorSpaceSRGB))?;
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                4 * width,
                Some(&space),
                flags,
            )?
        };
        draw(&bitmap);
    }
    Some(ColorImage::new(
        [width, height],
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
    let count = |ligatures| {
        shape(&text, Face::UI, ligatures, &mut Advances::default())
            .unwrap()
            .0
            .len()
    };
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
    let plane = COLS * rows(2) * 26 * 39;
    assert_ne!(draw(terminal)[..plane], draw(interface)[..plane]);
    // A fallback font would not fit the column.
    let (_, _, advance) = other_glyph('│', terminal).unwrap();
    assert_eq!(advance, terminal.advance('M'));
}

#[test]
fn fallback_covers_chinese_but_leaves_emoji_and_marks_to_runs() {
    assert!(other_glyph('中', Face::UI).is_some());
    assert!(other_glyph('é', Face::UI).is_some());
    assert!(other_glyph('⁴', Face::UI).is_some());
    assert!(other_glyph('⠋', Face::UI).is_some());
    assert!(other_glyph('⬛', Face::UI).is_some());
    assert!(other_glyph('\u{301}', Face::UI).is_none());
    assert!(other_glyph('🔒', Face::UI).is_none());
}

#[test]
fn symbols_come_from_fira_code_before_the_system_font() {
    let terminal = Face {
        size: 13.,
        terminal: true,
    };
    // SAFETY: The fonts are live.
    let glyphs = |font: &CTFont| unsafe { font.glyph_count() };
    for face in [Face::UI, terminal] {
        let fira = load_font(SYMBOL_FONT, face.size).unwrap();
        for ch in "→↑✓".chars() {
            let (font, _, _) = other_glyph(ch, face).unwrap();
            assert_eq!(glyphs(&font), glyphs(&fira), "{ch}");
        }
    }
}

#[test]
fn bundled_fonts_place_outlines_by_their_side_bearings() {
    // Subsetting can clear this flag, and Core Text then moves some glyphs.
    for font in [TERMINAL_FONT, SYMBOL_FONT] {
        let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let head = font[12..]
            .as_chunks::<16>()
            .0
            .iter()
            .take(tables)
            .find(|table| table.starts_with(b"head"))
            .unwrap();
        let at = u32::from_be_bytes(head[8..12].try_into().unwrap()) as usize;
        assert_ne!(font[at + 17] & 2, 0);
    }
}

#[test]
fn small_text_has_more_phases() {
    assert_eq!(
        [6., 9., 12., 16.6, 16.7, 24., 33.3, 33.4, 64.].map(phases),
        [5, 4, 3, 3, 2, 2, 2, 1, 1]
    );
    // Every plane of every size fits the texture that all adapters support.
    for tenths in 80..=640 {
        let px = tenths as f32 / 10.;
        let cells = px.ceil() as usize;
        for terminal in [false, true] {
            let inks = tints(Face { size: px, terminal }, cells).len();
            assert!(cells * COLS <= 2048 && rows(phases(px)) * (cells * 3 / 2) * inks <= 2048);
        }
    }
}

#[test]
fn positions_round_down_to_the_phases_of_the_first_display() {
    // First drawn at 1x, where 12-point text has three phases.
    assert_eq!(snap(5.32, 3, 3), (5, 0));
    assert_eq!(snap(5.33, 3, 3), (5, 1));
    assert_eq!(snap(5.66, 3, 3), (5, 2));
    // The last 26.6 step is past the last third.
    assert_eq!(snap(5.99, 3, 3), (6, 0));
    // Moved from a display at 2x, only the two halves are left.
    assert_eq!(snap(5.49, 2, 3), (5, 0));
    assert_eq!(snap(5.5, 2, 3), (5, 1));
    assert_eq!(snap(5.99, 2, 3), (5, 1));
    // And the other way round.
    assert_eq!(snap(5.34, 3, 2), (5, 0));
    assert_eq!(snap(5.66, 3, 2), (5, 1));
}

/// The output of a frame at `scale` that draws one label at (33, 46).
#[cfg(test)]
fn draw(ctx: &egui::Context, scale: f32, label: &str, color: Color32) -> egui::FullOutput {
    let mut raw = egui::RawInput::default();
    raw.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    ctx.run(raw, |ctx| {
        ctx.debug_painter().text(
            pos2(33., 46.),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.),
            color,
        );
    })
}

#[test]
fn moving_to_another_display_draws_new_glyphs_at_the_first_positions() {
    let color = Color32::from_gray(187);
    // The last letter starts 35.9375 points after the first.
    let show = |ctx: &egui::Context, scale: f32| {
        let output = draw(ctx, scale, "xxxxxA", color);
        let Shape::Mesh(mesh) = &output.shapes[0].shape else {
            panic!("expected native glyphs")
        };
        let [first, last] = [0, 5].map(|n| mesh.vertices[n * 4]);
        ((last.pos.x - first.pos.x) * scale, last.uv, mesh.texture_id)
    };
    let new = || {
        let ctx = egui::Context::default();
        super::theme::setup(&ctx, crate::settings::Theme::Dark);
        ctx
    };
    let (cold, moved) = (new(), new());
    let first = show(&cold, 1.);
    show(&moved, 2.);
    let second = show(&moved, 1.);
    // The same pixel with another image: two thirds against one half.
    assert_eq!([first.0, second.0], [35., 35.]);
    assert_ne!(first.1, second.1);
    // Both displays have sharp glyphs of their own, and moving back repeats
    // the first picture.
    let large = show(&cold, 2.);
    assert_ne!(large.2, first.2);
    let back = show(&cold, 1.);
    assert_eq!((back.0, back.1), (first.0, first.1));
}

#[test]
fn a_display_change_frees_the_textures_of_the_old_scale() {
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    let bytes = |scale| {
        // Freed textures leave at the end of the next frame.
        for _ in 0..2 {
            draw(&ctx, scale, "Session 中 😀", Color32::WHITE);
        }
        ctx.tex_manager()
            .read()
            .allocated()
            .filter(|(_, meta)| meta.name.starts_with("Roboto Mono"))
            .map(|(_, meta)| meta.bytes_used())
            .sum::<usize>()
    };
    let first = [bytes(1.), bytes(2.)];
    for _ in 0..3 {
        assert_eq!([bytes(1.), bytes(2.)], first);
    }
}

#[test]
fn marks_scripts_and_emoji_are_shaped_as_runs() {
    let mut advances = Advances::default();
    let mut runs = |text: &str| {
        let text: Vec<char> = text.chars().collect();
        let (glyphs, stops) = shape(&text, Face::UI, false, &mut advances).unwrap();
        // Every character keeps a caret position of its own.
        assert_eq!(stops.len(), text.len() + 1);
        assert!(stops.is_sorted() || text.contains(&'\u{645}'));
        glyphs
            .into_iter()
            .map(|(glyph, _)| match glyph {
                Glyph::Run(text, _) => text.to_string(),
                Glyph::Other(ch) => ch.to_string(),
                _ => ".".into(),
            })
            .collect::<Vec<_>>()
    };
    // Letters with marks become the one character for both.
    assert_eq!(runs("Cafe\u{301}x"), [".", ".", ".", "é", "."]);
    assert_eq!(runs("\u{1112}\u{1161}\u{11ab}"), ["한"]);
    // An Arabic phrase is one run, with its space but without those around it.
    let arabic = "\u{645}\u{631} \u{645}\u{631}";
    assert_eq!(runs(&format!("a{arabic}b")), [".", arabic, "."]);
    // So is a family, but not the text beside it.
    let family = "👨\u{200d}👩\u{200d}👧";
    assert_eq!(runs(&format!("中{family}中")), ["中", family, "中"]);
}

#[test]
fn emoji_keep_their_colors_whatever_the_ink() {
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    let output = draw(&ctx, 2., "😀", Color32::from_gray(187));
    let Shape::Mesh(mesh) = &output.shapes[0].shape else {
        panic!("expected a picture")
    };
    assert!(mesh.vertices.iter().all(|v| v.color == Color32::WHITE));
    let colorful = output.textures_delta.set.iter().any(|(id, delta)| {
        let egui::ImageData::Color(image) = &delta.image;
        *id == mesh.texture_id
            && delta.pos.is_some()
            && image
                .pixels
                .iter()
                .any(|p| p.a() == 255 && p.r() > p.b() + 80)
    });
    assert!(colorful);
}

#[test]
fn icons_and_control_characters_stay_with_egui() {
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    for label in ["\u{e4e0} 高风险", "\u{f115}", "a\tb"] {
        let output = draw(&ctx, 2., label, Color32::WHITE);
        assert!(
            matches!(&output.shapes[0].shape, Shape::Text(_)),
            "{label:?}"
        );
    }
}

#[test]
fn symbols_without_colors_take_the_ink() {
    let mut advances = Advances::default();
    let mut colored = |text: &str| advances.run(text, Face::UI).unwrap().1;
    assert!(colored("😀"));
    assert!(!colored("\u{2b22}"));
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    let output = draw(&ctx, 2., "\u{2b22}", Color32::from_gray(187));
    let brightest = output.textures_delta.set.iter().filter_map(|(_, delta)| {
        let egui::ImageData::Color(image) = &delta.image;
        delta.pos?;
        image.pixels.iter().map(|p| p.r()).max()
    });
    assert_eq!(brightest.max(), Some(187));
}

#[test]
fn right_to_left_selection_covers_the_selected_characters() {
    let text: Vec<char> = "a\u{645}\u{631}\u{62d}b".chars().collect();
    let (glyphs, stops) = shape(&text, Face::UI, false, &mut Advances::default()).unwrap();
    let extents: Vec<_> = (0..5).map(|i| extent(&text, &glyphs, &stops, i)).collect();
    assert!(extents.iter().all(|(left, right)| left < right));
    // The Arabic letters fill the space between "a" and "b", from the right.
    assert_eq!(extents[1].1, extents[4].0);
    assert_eq!(extents[2].1, extents[1].0);
    assert_eq!(extents[3], (extents[0].1, extents[2].0));
}

#[test]
fn wrapped_text_keeps_runs_where_its_caret_is() {
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    let is_text = |text: &str| {
        let mut text = text.to_owned();
        let mut raw = egui::RawInput::default();
        raw.viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(2.);
        let output = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.add(egui::TextEdit::multiline(&mut text).frame(false));
            });
        });
        output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Text(_)))
    };
    assert!(is_text("😀😀x"));
    assert!(is_text("e\u{301}x"));
    assert!(!is_text("echo 中文 é"));
}

#[test]
fn a_ligature_leaves_its_characters_to_a_following_mark() {
    let joined = join(&['=', '=', '\u{338}']);
    assert!(joined.iter().all(|&j| j == Joined::Plain));
}

#[test]
fn a_wide_run_moves_to_a_larger_page() {
    let ctx = egui::Context::default();
    super::theme::setup(&ctx, crate::settings::Theme::Dark);
    let text = "\u{645}\u{631}\u{62d}\u{628}\u{627} ".repeat(25);
    draw(&ctx, 2., text.trim(), Color32::WHITE);
    let output = draw(&ctx, 2., text.trim(), Color32::WHITE);
    assert!(matches!(&output.shapes[0].shape, Shape::Mesh(_)));
}
