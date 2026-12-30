use super::theme::{Palette, hex};
use crate::session::Session;
use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Point, Side},
    term::{
        RenderableContent, RenderableCursor, TermMode,
        cell::{Cell, Flags},
    },
    vte::ansi::{Color, CursorShape, NamedColor},
};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2, pos2, vec2};

struct Tile {
    col: usize,
    row: usize,
    cell: Cell,
    selected: bool,
    fg: Color32,
    bg: Color32,
    /// The underline of an address.
    line: Option<Color32>,
}

struct Screen {
    tiles: Vec<Tile>,
    cursor: RenderableCursor,
    offset: usize,
    canvas: Color32,
    caret: Color32,
}

use crate::input;
use alacritty_terminal::{
    event::WindowSize,
    grid::Scroll,
    selection::{Selection, SelectionType},
    term::viewport_to_point,
};
use egui::{FontId, PointerButton, Sense, Stroke, StrokeKind, Ui};
use std::time::Duration;
use unicode_width::UnicodeWidthChar;

impl Screen {
    /// Map literal matches back to cells, including wide and combining characters.
    fn highlight_text(&mut self, patterns: &[String; 7]) {
        if patterns.iter().all(String::is_empty) {
            return;
        }
        let mut text = String::new();
        let mut offsets = Vec::new();
        for row in self.tiles.chunk_by_mut(|a, b| a.row == b.row) {
            text.clear();
            offsets.clear();
            let mut col = 0;
            for tile in row.iter() {
                text.extend(std::iter::repeat_n(' ', tile.col.saturating_sub(col)));
                offsets.push(text.len());
                if tile.cell.flags.contains(Flags::HIDDEN) {
                    text.push('\0');
                } else {
                    text.push(tile.cell.c);
                    if let Some(extra) = tile.cell.zerowidth() {
                        text.extend(extra);
                    }
                }
                col = tile.col + 1 + usize::from(tile.cell.flags.contains(Flags::WIDE_CHAR));
            }
            for (pattern, rgb) in patterns.iter().zip(super::popup::COLORS) {
                if pattern.is_empty() {
                    continue;
                }
                for (start, _) in text.match_indices(pattern) {
                    let first = offsets.partition_point(|&n| n < start);
                    let end = offsets.partition_point(|&n| n < start + pattern.len());
                    for tile in &mut row[first..end] {
                        if !tile.selected {
                            tile.bg = hex(rgb);
                            tile.fg = if tile.bg.intensity() > 0.5 {
                                Color32::BLACK
                            } else {
                                Color32::WHITE
                            };
                        }
                    }
                }
            }
        }
    }

    // Snapshot only visible, non-empty cells so layout and painting never block the PTY reader.
    fn capture(content: RenderableContent<'_>, p: Palette) -> Self {
        let resolve = |color| p.resolve(color, content.colors);
        let canvas = resolve(Color::Named(NamedColor::Background));
        let mut tiles = Vec::new();
        for indexed in content.display_iter {
            let c = indexed.cell;
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let selected = content.selection.is_some_and(|s| {
                s.contains_cell(&indexed, content.cursor.point, content.cursor.shape)
            });
            if c.c == ' '
                && !selected
                && c.bg == Color::Named(NamedColor::Background)
                && !c
                    .flags
                    .intersects(Flags::INVERSE | Flags::ALL_UNDERLINES | Flags::STRIKEOUT)
            {
                continue;
            }
            let mut fg = resolve(c.fg);
            let mut bg = resolve(c.bg);
            if c.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if c.flags.contains(Flags::DIM) {
                let [r, g, b, _] = fg.to_array();
                fg = Color32::from_rgb(r / 2, g / 2, b / 2);
            }
            if selected {
                bg = hex(0x0065e0);
                fg = Color32::WHITE;
            }
            tiles.push(Tile {
                col: indexed.point.column.0,
                row: (indexed.point.line.0 + content.display_offset as i32) as usize,
                cell: c.clone(),
                selected,
                fg,
                bg,
                line: None,
            });
        }
        Self {
            tiles,
            cursor: content.cursor,
            offset: content.display_offset,
            canvas,
            caret: resolve(Color::Named(NamedColor::Cursor)),
        }
    }
}

#[derive(Clone, Copy)]
struct Metrics {
    area: Rect,
    cell: Vec2,
    cols: usize,
    rows: usize,
}

impl Metrics {
    fn new(ui: &Ui, rect: Rect, font: &FontId, display: &Display<'_>) -> Self {
        let scale = ui.ctx().pixels_per_point();
        let glyph = ui.fonts_mut(|f| f.glyph_width(font, 'M'));
        let factor = spacing(display.preferences.character_spacing);
        let text_cell = (glyph * factor * scale).ceil() / scale;
        let margin_cell = (glyph * scale).ceil() / scale;
        // Match the glyph atlas advance for terminal columns. Keep the
        // timestamp and number margins on integral device pixels.
        let advance = if cfg!(target_os = "macos")
            && display.preferences.font_face() == crate::TerminalFont::RobotoMono
            && matches!(scale, 1. | 2.)
        {
            super::theme::glyph_advance('M', font.size) * factor
        } else {
            text_cell
        };
        let cell = vec2(
            advance,
            row_height(font.size, display.preferences.line_spacing),
        );
        let mut area = rect;
        // Preserve usable input columns when a split becomes too narrow for both margins.
        let numbers = display.numbers && rect.width() >= cell.x * 18.;
        let timestamp = display.timestamp && rect.width() >= cell.x * 40.;
        let margin = if timestamp { 11. * margin_cell } else { 0. }
            + if numbers { 6. * margin_cell + 1. } else { 4. };
        area.min.x += margin;
        area.max.x -= (rect.width() / 4.).min(SCROLLBAR);
        // The terminal reports a whole-pixel cell size to the PTY. Keep its
        // column count stable while Core Text renders fractional advances.
        let mut cols = (area.width() / text_cell)
            .floor()
            .clamp(2., u16::MAX as f32) as usize;
        if display.preferences.wrap_column > 0 {
            cols = cols.min(usize::from(display.preferences.wrap_column).max(2));
        }
        let rows = (area.height() / cell.y).floor().clamp(1., u16::MAX as f32) as usize;
        Self {
            area,
            cell,
            cols,
            rows,
        }
    }

    fn size(self) -> WindowSize {
        WindowSize {
            num_cols: self.cols as u16,
            num_lines: self.rows as u16,
            cell_width: self.cell.x.round() as u16,
            cell_height: self.cell.y.round() as u16,
        }
    }

    fn at(self, pos: Pos2) -> (usize, usize, Side) {
        let mut delta = pos - self.area.min;
        delta.x /= self.cell.x;
        delta.y /= self.cell.y;
        let col = (delta.x as usize).min(self.cols - 1);
        let row = (delta.y as usize).min(self.rows - 1);
        (
            col,
            row,
            if delta.x - col as f32 >= 0.5 {
                Side::Right
            } else {
                Side::Left
            },
        )
    }

    fn rect(self, col: usize, row: usize, wide: bool) -> Rect {
        let pos = self.area.min + vec2(self.cell.x * col as f32, self.cell.y * row as f32);
        Rect::from_min_size(
            pos,
            if wide {
                vec2(2. * self.cell.x, self.cell.y)
            } else {
                self.cell
            },
        )
    }
}

mod correction;
mod lines;
mod pointer;
mod syntax;

const SCROLLBAR: f32 = 18.;

/// Zero selects the automatic spacing. Very tight values stay legible.
fn spacing(factor: f32) -> f32 {
    if factor == 0. { 1. } else { factor.max(0.5) }
}

pub(super) fn row_height(size: f32, line_spacing: f32) -> f32 {
    (size * 1.38 * spacing(line_spacing)).round()
}

pub(super) fn terminal_id(id: u64) -> egui::Id {
    egui::Id::new(("terminal", id))
}

/// Suggested text after the cursor. It is only painted, never part of the grid.
pub struct Ghost<'a> {
    pub text: &'a str,
    /// The current candidate and how many there are.
    pub position: (usize, usize),
}

pub struct Display<'a> {
    pub preferences: &'a crate::Interface,
    pub timestamp: bool,
    pub numbers: bool,
    pub palette: Palette,
    pub font_size: f32,
    pub focused: bool,
    pub enabled: bool,
    pub plain: bool,
    pub preedit: &'a str,
    pub correction: Option<&'a mut super::correction::Correction>,
    pub ghost: Option<Ghost<'a>>,
    pub blink_elapsed: Duration,
    pub hide_pointer: bool,
}

type Place = (usize, usize);

/// Lay out a suggestion over blank cells, wrapping like the shell will once it is
/// accepted. Text that does not fit is cut with an ellipsis.
fn arrange(
    text: &str,
    start: Place,
    (cols, rows): Place,
    used: impl Fn(usize, usize) -> bool,
) -> (Vec<(char, usize, usize)>, Place) {
    let (mut col, mut row) = start;
    let mut cells: Vec<(char, usize, usize)> = Vec::new();
    for c in text.chars() {
        let width = c.width().unwrap_or(0);
        if width == 0 {
            continue;
        }
        if col + width > cols {
            (col, row) = (0, row + 1);
        }
        if row >= rows || (col..col + width).any(|n| used(n, row)) {
            if let Some(last) = cells.last_mut() {
                last.0 = '…';
            }
            break;
        }
        cells.push((c, col, row));
        col += width;
    }
    (cells, (col, row))
}

/// The columns of the word that touches `col`, and of the pair of brackets beside it.
fn around(text: &[char], col: usize) -> (Option<(usize, usize)>, Option<[usize; 2]>) {
    let word = |i: usize| {
        text.get(i)
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    };
    let at = [Some(col), col.checked_sub(1)]
        .into_iter()
        .flatten()
        .find(|i| word(*i));
    let word = at.map(|i| {
        let start = (0..i).rev().take_while(|i| word(*i)).last().unwrap_or(i);
        let end = (i..text.len()).take_while(|i| word(*i)).last().unwrap_or(i);
        (start, end + 1)
    });
    let partner = |i: usize| {
        let open = *text.get(i)?;
        let (close, forward) = match open {
            '(' => (')', true),
            '[' => (']', true),
            '{' => ('}', true),
            ')' => ('(', false),
            ']' => ('[', false),
            '}' => ('{', false),
            _ => return None,
        };
        let mut depth = 0;
        let mut found = |j: &usize| {
            if text[*j] == open {
                depth += 1;
            } else if text[*j] == close {
                depth -= 1;
            }
            depth == 0
        };
        let j = if forward {
            (i..text.len()).find(&mut found)
        } else {
            (0..=i).rev().find(&mut found)
        }?;
        Some([i, j])
    };
    let pair = col
        .checked_sub(1)
        .and_then(partner)
        .or_else(|| partner(col));
    (word, pair)
}

fn marks(paint: &egui::Painter, screen: &Screen, m: Metrics, (col, row): Place, d: &Display<'_>) {
    let mut line = vec![' '; m.cols];
    for t in screen
        .tiles
        .iter()
        .filter(|t| t.row == row && t.col < m.cols)
    {
        line[t.col] = t.cell.c;
        // Both columns of a wide character belong to the same word.
        if t.cell.flags.contains(Flags::WIDE_CHAR) && t.col + 1 < m.cols {
            line[t.col + 1] = t.cell.c;
        }
    }
    let (word, pair) = around(&line, col);
    let mark = |start: usize, end: usize, fill: Color32, edge: Color32| {
        let r = m
            .rect(start, row, false)
            .with_max_x(m.rect(end, row, false).left());
        paint.rect(
            r.shrink2(vec2(0., 0.5)),
            2.5,
            fill,
            Stroke::new(1_f32, edge),
            StrokeKind::Inside,
        );
    };
    if d.preferences.caret_word
        && let Some((start, end)) = word
    {
        let ink = d.palette.foreground;
        mark(
            start,
            end,
            ink.gamma_multiply(0.15),
            ink.gamma_multiply(0.09),
        );
    }
    if d.preferences.highlight_pair
        && let Some(pair) = pair
    {
        let ink = hex(0x12b2b6);
        for i in pair {
            mark(i, i + 1, ink.gamma_multiply(0.4), ink.gamma_multiply(0.86));
        }
    }
}

pub fn show(
    ui: &mut Ui,
    id: u64,
    rect: Rect,
    s: &mut Session,
    display: Display<'_>,
) -> egui::Response {
    let lang = crate::Language::current(ui.ctx());
    let p = display.palette;
    let font = FontId::new(display.font_size, display.preferences.font_face().family());
    let m = Metrics::new(ui, rect, &font, &display);
    s.resize(m.size());
    let response = ui.interact(rect, terminal_id(id), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Panel,
            true,
            lang.pick("Terminal Pane", "终端窗格"),
        )
    });
    if display.enabled {
        pointer::interact(
            ui,
            &response,
            m,
            s,
            display.preferences,
            display.hide_pointer,
        );
    }
    if response.secondary_clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let row = m.at(pos).1;
        let source = s.lines.sources.get(row).copied().unwrap_or(row);
        let line = source as i32 - s.grid.lock().grid().display_offset() as i32;
        ui.data_mut(|d| d.insert_temp(response.id.with("command-line"), line));
    }
    let live = !s.exited();
    let (mut screen, blink, history, observed) = {
        let mut term = s.grid.lock();
        let screen = Screen::capture(term.renderable_content(), p);
        let row = screen.cursor.point.line.0 + screen.offset as i32;
        let shown = screen
            .tiles
            .last()
            .map_or(0, |v| v.row + 1)
            .max((row + 1).max(0) as usize)
            .min(m.rows);
        let observed = s.lines.observe(&mut term, shown);
        (
            screen,
            term.cursor_style().blinking,
            term.history_size(),
            observed,
        )
    };
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 0., screen.canvas);
    let view = lines::draw(ui, &mut screen, observed, m, rect, &display);
    screen.highlight_text(&s.highlights);
    s.lines.sources = view.sources;
    let point = screen.cursor.point;
    let row = view.cursor_row;
    let visible = (0..m.rows as i32).contains(&row);
    let cursor = m.rect(point.column.0, row.max(0) as usize, false);
    s.caret = if visible && live {
        cursor
    } else {
        Rect::NOTHING
    };
    let mut shape = screen.cursor.shape;
    if !visible {
        shape = CursorShape::Hidden;
    } else if shape != CursorShape::Hidden {
        if !display.focused {
            shape = CursorShape::Hidden;
        } else if blink && display.preedit.is_empty() {
            let half = (display.preferences.blink_period.max(0.1) * 1000.).round() as u64;
            let phase = display.blink_elapsed.as_millis() as u64 % (half * 2);
            if phase >= half {
                shape = CursorShape::Hidden;
            }
            ui.ctx()
                .request_repaint_after(Duration::from_millis(half - phase % half));
        }
    }

    for t in &screen.tiles {
        if t.bg != screen.canvas {
            paint.rect_filled(
                m.rect(t.col, t.row, t.cell.flags.contains(Flags::WIDE_CHAR)),
                0.,
                t.bg,
            );
        }
    }
    if display.focused && visible && screen.offset == 0 {
        marks(&paint, &screen, m, (point.column.0, row as usize), &display);
    }
    match shape {
        CursorShape::Block => {
            // Its fractional sides are blended. At other scales the rows are fractional
            // too, and it would bleed into the next one.
            let block = egui::epaint::RectShape::filled(cursor, 0., screen.caret);
            let snap = !matches!(ui.ctx().pixels_per_point(), 1. | 2.);
            paint.add(block.with_round_to_pixels(snap));
        }
        CursorShape::Beam => {
            paint.rect_filled(
                Rect::from_min_size(
                    cursor.min,
                    vec2(display.preferences.caret_width, cursor.height()),
                ),
                0.,
                screen.caret,
            );
        }
        CursorShape::Underline => {
            paint.hline(
                cursor.x_range(),
                cursor.bottom() - 1.,
                Stroke::new(2.0_f32, screen.caret),
            );
        }
        CursorShape::HollowBlock => {
            paint.rect_stroke(
                cursor,
                0.,
                Stroke::new(1.0_f32, screen.caret),
                StrokeKind::Inside,
            );
        }
        CursorShape::Hidden => (),
    }
    let mut glyphs = std::collections::HashMap::new();
    for t in &screen.tiles {
        let flags = t.cell.flags;
        if flags.contains(Flags::HIDDEN) {
            continue;
        }
        let cell = m.rect(t.col, t.row, flags.contains(Flags::WIDE_CHAR));
        let fg = if shape == CursorShape::Block && t.col == point.column.0 && t.row == row as usize
        {
            screen.canvas
        } else {
            t.fg
        };
        if let Some(ink) = t.line {
            let line =
                Rect::from_x_y_ranges(cell.x_range(), cell.bottom() - 2. ..=cell.bottom() - 1.);
            paint.rect_filled(line, 0., ink);
        }
        if flags.contains(Flags::WIDE_CHAR)
            && super::icons::terminal_emoji(&paint, cell, t.cell.c, font.size)
        {
            continue;
        }
        if t.cell.c != ' ' {
            let italic = flags.contains(Flags::ITALIC);
            let layout = |c: char| {
                let job = egui::text::LayoutJob::single_section(
                    c.into(),
                    egui::TextFormat {
                        font_id: font.clone(),
                        italics: italic,
                        ..Default::default()
                    },
                );
                paint.layout_job(job)
            };
            let mut glyph = |c| {
                glyphs
                    .entry((c, italic))
                    .or_insert_with(|| layout(c))
                    .clone()
            };
            // Marks go over the letter, whatever advance their font gives them.
            for mark in t.cell.zerowidth().unwrap_or_default() {
                let mark = glyph(*mark);
                let origin = pos2(
                    cell.center().x - mark.mesh_bounds.center().x,
                    cell.center().y - mark.size().y * 0.5,
                );
                paint.galley_with_override_text_color(origin, mark, fg);
            }
            let glyph = glyph(t.cell.c);
            let origin = pos2(cell.left(), cell.center().y - glyph.size().y * 0.5);
            paint.galley_with_override_text_color(origin, glyph, fg);
        }
        if flags.intersects(Flags::ALL_UNDERLINES) {
            paint.hline(cell.x_range(), cell.bottom() - 2., Stroke::new(1.0_f32, fg));
            if flags.contains(Flags::DOUBLE_UNDERLINE) {
                paint.hline(cell.x_range(), cell.bottom() - 4., Stroke::new(1.0_f32, fg));
            }
        }
        if flags.contains(Flags::STRIKEOUT) {
            let y = cell.center().y;
            let line = Rect::from_x_y_ranges(cell.x_range(), y..=y + 1.);
            paint.rect_filled(line, 0., fg.gamma_multiply(0.6));
        }
    }
    if let Some(ghost) = &display.ghost
        && visible
        && screen.offset == 0
    {
        let used = |col, row| screen.tiles.iter().any(|t| (t.col, t.row) == (col, row));
        let ink = p.foreground.lerp_to_gamma(screen.canvas, 0.55);
        let start = (point.column.0, row as usize);
        let (cells, end) = arrange(ghost.text, start, (m.cols, m.rows), used);
        for (c, col, row) in cells {
            let cell = m.rect(col, row, false);
            let ink = if shape == CursorShape::Block && (col, row) == start {
                screen.canvas
            } else {
                ink
            };
            let glyph = paint.layout_no_wrap(c.to_string(), font.clone(), ink);
            paint.galley(
                pos2(cell.left(), cell.center().y - glyph.size().y * 0.5),
                glyph,
                ink,
            );
        }
        let (index, count) = ghost.position;
        let label = format!("{index}/{count}");
        if count > 1 && end.0 + label.len() + 2 <= m.cols {
            let cell = m.rect(end.0 + 1, end.1, false);
            paint.text(
                cell.left_center(),
                egui::Align2::LEFT_CENTER,
                label,
                FontId::proportional(display.font_size * 0.75),
                ink,
            );
        }
    }
    if display.focused && !s.exited() {
        ui.ctx().output_mut(|o| {
            o.ime = Some(egui::output::IMEOutput {
                rect,
                cursor_rect: cursor.intersect(rect),
            })
        });
        if !display.preedit.is_empty() {
            let galley = paint.layout_no_wrap(display.preedit.into(), font, p.text);
            let pos = pos2(
                cursor
                    .left()
                    .min(rect.right() - galley.size().x - 4.)
                    .max(rect.left()),
                cursor.top(),
            );
            let area = Rect::from_min_size(pos, galley.size());
            paint.rect_filled(area.expand(2.), 2., p.raised);
            paint.hline(
                area.x_range(),
                area.bottom(),
                Stroke::new(1.5_f32, p.accent),
            );
            paint.galley(pos, galley, p.text);
        }
    }
    if history > 0 {
        let total = history + m.rows;
        let height = (rect.height() * m.rows as f32 / total as f32).max(22.);
        let y =
            rect.top() + (rect.height() - height) * (1. - screen.offset as f32 / history as f32);
        paint.rect_filled(
            Rect::from_min_size(
                pos2(m.area.right() + 1., y),
                vec2((rect.right() - m.area.right() - 2.).max(1.), height),
            ),
            0.,
            if p.dark { hex(0x454545) } else { hex(0xafafaf) },
        );
    }
    if visible
        && display.enabled
        && screen.offset == 0
        && let Some(check) = display.correction
    {
        correction::draw(ui, m, &screen, s, check, p);
    }
    for at in view.wraps {
        lines::wrap_symbol(&paint, at);
    }
    response
}
#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::{
        Term,
        event::VoidListener,
        term::{Config, test::TermSize},
        vte::ansi::Processor,
    };

    #[test]
    fn capture_preserves_wide_combining_and_truecolor_cells() {
        let mut t = Term::new(Config::default(), &TermSize::new(20, 5), VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut t, "\x1b[38;2;25;68;200m中e\u{301}\x1b[7mX".as_bytes());
        let p = Palette::new(true);
        let s = Screen::capture(t.renderable_content(), p);
        assert_eq!(s.tiles.len(), 3);
        assert_eq!(s.tiles[0].cell.c, '中');
        assert_eq!(s.tiles[0].fg, Color32::from_rgb(25, 68, 200));
        assert_eq!(s.tiles[1].col, 2);
        assert_eq!(s.tiles[1].cell.zerowidth(), Some(&['\u{301}'][..]));
        assert_eq!(s.tiles[2].bg, s.tiles[0].fg);
        assert_eq!(s.cursor.point.column.0, 4);
    }

    #[test]
    fn the_word_and_the_brackets_beside_the_caret_are_found() {
        let line: Vec<char> = "echo aa (b(c)) end".chars().collect();
        assert_eq!(around(&line, 7).0, Some((5, 7)));
        assert_eq!(around(&line, 0).0, Some((0, 4)));
        assert_eq!(around(&line, 14), (None, Some([13, 8])));
        assert_eq!(around(&line, 8).1, Some([8, 13]));
        assert_eq!(around(&line, 11), (Some((11, 12)), Some([10, 12])));
        assert_eq!(around(&['(', 'a'], 0).1, None);
        assert_eq!(around(&[], 0), (None, None));
    }

    #[test]
    fn suggestions_wrap_wide_text_and_never_cover_output() {
        let blank = |_, _| false;
        let (cells, end) = arrange("a中b", (7, 0), (10, 3), blank);
        assert_eq!(cells, [('a', 7, 0), ('中', 8, 0), ('b', 0, 1)]);
        assert_eq!(end, (1, 1));
        // A wide character never straddles the edge.
        let (cells, _) = arrange("中", (9, 0), (10, 3), blank);
        assert_eq!(cells, [('中', 0, 1)]);
        let (cells, _) = arrange("abcd", (8, 2), (10, 3), blank);
        assert_eq!(cells, [('a', 8, 2), ('…', 9, 2)]);
        let (cells, _) = arrange("abcd", (0, 0), (10, 3), |col, _| col == 2);
        assert_eq!(cells, [('a', 0, 0), ('…', 1, 0)]);
    }

    #[test]
    fn fractional_advances_keep_selection_and_cursor_on_the_same_column() {
        let m = Metrics {
            area: Rect::from_min_size(pos2(331., 94.), vec2(617., 342.)),
            cell: vec2(7.796875, 18.),
            cols: 77,
            rows: 19,
        };
        assert_eq!(m.size().num_cols, 77);
        assert_eq!(m.size().cell_width, 8);
        for n in 0..77 {
            let r = m.rect(n, 2, false);
            assert_eq!(m.at(r.left_center() + vec2(0.25, 0.)), (n, 2, Side::Left));
            assert_eq!(m.at(r.right_center() - vec2(0.25, 0.)), (n, 2, Side::Right));
        }
        assert!((2. * m.rect(67, 0, false).left() - 1706.78).abs() < 0.05);
    }

    #[test]
    fn pointer_maps_to_nearest_cell_even_when_dragged_outside() {
        let m = Metrics {
            area: Rect::from_min_size(pos2(10., 12.), vec2(100., 60.)),
            cell: vec2(10., 20.),
            cols: 10,
            rows: 3,
        };
        assert_eq!(m.at(pos2(11., 13.)), (0, 0, Side::Left));
        assert_eq!(m.at(pos2(25., 36.)), (1, 1, Side::Right));
        assert_eq!(m.at(pos2(200., 150.)), (9, 2, Side::Right));
        assert_eq!(m.at(pos2(-30., -9.)), (0, 0, Side::Left));
    }
}
