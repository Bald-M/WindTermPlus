use super::*;
use crate::session::lines::Annotation;

/// Tints the default foreground of the visible text and returns, for each prompt
/// row, how often the original lays its translucent band over it. Explicit SGR
/// colors, selected cells and inverse video stay as the application set them.
fn highlight(tiles: &mut [Tile], lines: &[Annotation], cols: usize, p: Palette) -> Vec<usize> {
    let mut bands = vec![0; lines.len()];
    let mut row = 0;
    let mut rest = tiles;
    while row < lines.len() {
        let mut end = row + 1;
        while end < lines.len() && lines[end].continued {
            end += 1;
        }
        let (tiles, tail) = rest.split_at_mut(rest.partition_point(|t| t.row < end));
        rest = tail;
        if lines[row].plain || (tiles.is_empty() && lines[row].prompt.is_none()) {
            row = end;
            continue;
        }
        let place = |t: &Tile| (t.row - row) * cols + t.col;
        let length = tiles.last().map_or(0, |t| place(t) + 1);
        let mut text = vec![' '; length];
        for tile in tiles.iter() {
            text[place(tile)] = tile.cell.c;
        }
        let sign = lines[row].prompt.filter(|&n| n < length);
        let inks = syntax::styles(&text, sign);
        if sign.is_some() {
            for (n, times) in layers(&inks, cols).into_iter().enumerate() {
                bands[row + n] = times;
            }
        }
        for tile in tiles.iter_mut() {
            let Some(ink) = inks[place(tile)] else {
                continue;
            };
            if tile.cell.fg == Color::Named(NamedColor::Foreground)
                && tile.fg == p.foreground
                && !tile.cell.flags.intersects(Flags::INVERSE | Flags::DIM)
            {
                tile.fg = ink.color(p.dark);
                tile.line = ink.underline(p.dark);
            }
        }
        row = end;
    }
    bands
}

/// How often the original lays the band under each row of a command: twice for each
/// plain run, once where a run continues from the row above, and twice more under
/// the last row.
fn layers(inks: &[Option<syntax::Ink>], cols: usize) -> Vec<usize> {
    let last = inks.len().saturating_sub(1) / cols;
    let rows = inks.chunks(cols).enumerate().map(|(n, part)| {
        let start = n * cols;
        let continues = n > 0 && inks[start].is_none() && inks[start - 1].is_none();
        let runs = part.chunk_by(|a, b| a == b).filter(|run| run[0].is_none());
        2 * runs.count() + 2 * usize::from(n == last) - usize::from(continues)
    });
    rows.collect()
}

fn band(p: Palette, times: usize) -> Color32 {
    if p.dark {
        return hex(0x262626);
    }
    // Light green at an alpha of 10, rounded after each layer as Qt does.
    let mut channels = [255_u32; 3];
    for _ in 0..times {
        for (value, layer) in channels.iter_mut().zip([6, 9, 6]) {
            *value = (*value * 245 + 127) / 255 + layer;
        }
    }
    let [r, g, b] = channels.map(|v| v as u8);
    Color32::from_rgb(r, g, b)
}

/// The arrow at the end of a wrapped row.
pub(super) fn wrap_symbol(paint: &egui::Painter, at: Pos2) {
    let stroke = Stroke::new(0.8_f32, hex(0x00a0c0));
    let line = |points: &[(f32, f32)]| {
        let points = points.iter().map(|&(x, y)| at + vec2(x, y)).collect();
        paint.add(egui::Shape::line(points, stroke));
    };
    line(&[(-7., -3.), (-2.7, -3.), (-2.7, 3.4), (-7., 3.4)]);
    line(&[(-4.2, -0.2), (-7., 3.4), (-4.2, 7.)]);
}

fn half(ink: Color32) -> Color32 {
    Color32::from_rgba_premultiplied(ink.r() / 2, ink.g() / 2, ink.b() / 2, 128)
}

/// A line one point wide. Between two pixels of a 1x screen it covers half of both.
fn thin_line(paint: &egui::Painter, line: Rect, ink: Color32) {
    if paint.pixels_per_point() == 1. {
        let line = Rect::from_min_max(line.min.floor(), line.max.ceil());
        paint.rect_filled(line, 0., half(ink));
    } else {
        paint.rect_filled(line, 0., ink);
    }
}

/// The line beside the output that starts at `first`, down to the next prompt.
fn output_line(
    paint: &egui::Painter,
    m: Metrics,
    y: f32,
    lines: &[Annotation],
    first: usize,
    button: Option<f32>,
) {
    let ink = hex(0x909090);
    let x = fold_center(m, y).x;
    let end = lines[first..].iter().position(|line| line.prompt.is_some());
    let rows = end.unwrap_or(lines.len() - first) + first;
    let row = |n: usize| y + m.cell.y * n as f32;
    let (top, base) = match button {
        Some(below) => (y + below, first - 1),
        None => (y - m.cell.y / 2., 0),
    };
    let bottom = if end.is_some() {
        row(rows - 1 - base)
    } else {
        row(rows - 1 - base) + m.cell.y / 2.
    };
    let stem = Rect::from_min_max(pos2(x - 0.5, top), pos2(x + 0.5, bottom));
    thin_line(paint, stem, ink);
    if end.is_some() {
        let foot = Rect::from_min_max(pos2(x, bottom - 0.5), pos2(x + 3., bottom + 0.5));
        thin_line(paint, foot, ink);
    }
}

fn fold_center(m: Metrics, y: f32) -> Pos2 {
    pos2(m.area.left() - m.cell.x * 1.65, y).round()
}

fn fold_button(ui: &mut Ui, id: egui::Id, at: Pos2, ground: Color32, folded: &mut bool) {
    let lang = crate::Language::current(ui.ctx());
    let r = Rect::from_center_size(at, vec2(9., 9.));
    let response = ui
        .interact(r.expand(2.), id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *folded = !*folded;
    }
    let paint = ui.painter();
    let color = if response.hovered() {
        hex(0x007acc)
    } else {
        hex(0x909090)
    };
    let part =
        |left, top, width, height| Rect::from_min_size(at + vec2(left, top), vec2(width, height));
    if *folded {
        paint.rect_filled(part(-4., -4., 9., 9.), 0., color);
        paint.rect_filled(part(-2., 0., 5., 1.), 0., ground);
        paint.rect_filled(part(0., -2., 1., 5.), 0., ground);
    } else {
        // The pens meet in a corner that is cut off, half a pixel on a 2x screen.
        if paint.pixels_per_point() == 2. {
            for edge in [-4.5, 4.] {
                paint.rect_filled(part(-4.5, edge, 9., 0.5), 0., half(color));
            }
        }
        for edge in [-4.5, 3.5] {
            thin_line(paint, part(-4., edge, 8., 1.), color);
            thin_line(paint, part(edge, -4., 1., 8.), color);
        }
        paint.rect_filled(part(-2., 0., 5., 1.), 0., color);
    }
    response.on_hover_text(if *folded {
        lang.pick("Expand Output", "展开输出")
    } else {
        lang.pick("Fold Output", "折叠输出")
    });
}

pub(super) struct View {
    pub sources: Vec<usize>,
    pub cursor_row: i32,
    /// Where wrapped rows end. The arrows go over the scroll bar.
    pub wraps: Vec<Pos2>,
}

pub(super) fn draw(
    ui: &mut Ui,
    screen: &mut Screen,
    lines: &mut [Annotation],
    m: Metrics,
    rect: Rect,
    display: &Display<'_>,
) -> View {
    let p = display.palette;
    let paint = ui.painter_at(rect);
    let font = FontId::new(display.font_size, display.preferences.font_face().family());
    let cursor = screen.cursor.point.line.0 + screen.offset as i32;
    let mut cursor_row = cursor;
    let mut wraps = Vec::new();
    let mut sources = Vec::with_capacity(m.rows);
    let mut mapping = vec![None; lines.len()];
    let timestamp = display.timestamp && rect.width() >= m.cell.x * 40.;
    let numbers = display.numbers && rect.width() >= m.cell.x * 18.;
    if display.preferences.show_markers {
        for column in display
            .preferences
            .columns
            .split(',')
            .filter_map(|v| v.trim().parse::<usize>().ok())
            .filter(|n| *n > 0 && *n <= m.cols)
        {
            let x = m.area.left() + column as f32 * m.cell.x;
            match display.preferences.marker_style {
                crate::MarkerStyle::Line => {
                    paint.vline(x, rect.y_range(), Stroke::new(0.5_f32, p.line));
                }
                crate::MarkerStyle::Background => {
                    let column = Rect::from_x_y_ranges(x..=x + m.cell.x, rect.y_range());
                    paint.rect_filled(column, 0., p.canvas.lerp_to_gamma(p.text, 0.12));
                }
            }
        }
    }
    let bands = if display.plain {
        vec![0; lines.len()]
    } else {
        highlight(&mut screen.tiles, lines, m.cols, p)
    };
    let mut skip_to = 0;
    let mut first = 0;
    for index in 0..lines.len() {
        let end = first + screen.tiles[first..].partition_point(|t| t.row == index);
        let tiles = &mut screen.tiles[first..end];
        first = end;
        if index < skip_to {
            continue;
        }
        let row = sources.len();
        mapping[index] = Some(row);
        sources.push(index);
        let active = index as i32 == cursor;
        if active {
            cursor_row = row as i32;
        }
        let cell = m.rect(0, row, false);
        let y = cell.center().y;
        let left = pos2(rect.left(), cell.top());
        if display.preferences.alternate_rows && index % 2 != 0 {
            paint.rect_filled(
                Rect::from_min_size(cell.min, vec2(m.area.width(), m.cell.y)),
                0.,
                p.canvas.lerp_to_gamma(p.text, 0.045),
            );
        }
        if active && display.preferences.caret_line {
            paint.rect_filled(
                Rect::from_min_max(left, cell.left_bottom()),
                0.,
                p.caret_margin,
            );
            paint.rect_filled(
                Rect::from_min_size(cell.min, vec2(m.area.width(), m.cell.y)),
                0.,
                p.caret_line,
            );
        }
        let info = lines[index];
        if timestamp {
            paint.text(
                pos2(rect.left() + 4., y),
                egui::Align2::LEFT_CENTER,
                info.time.format("[%H:%M:%S]"),
                font.clone(),
                if active { hex(0xff008f) } else { hex(0x808080) },
            );
        }
        if numbers {
            let label = if info.continued {
                "-".into()
            } else {
                info.number.to_string()
            };
            // Aligning to the right would round the width of the text. The margin
            // does not take part in the character spacing.
            let digit = m.cell.x / spacing(display.preferences.character_spacing);
            let width = digit * label.len() as f32;
            paint.text(
                pos2(m.area.left() - m.cell.x * 2.6 - width + 0.25, y),
                egui::Align2::LEFT_CENTER,
                label,
                font.clone(),
                if active { hex(0xff008f) } else { hex(0x2b91af) },
            );
        }
        // The last line of the buffer has no end yet, so its prompt is still open.
        // A fold button takes the place of the last plain run.
        let button =
            info.folded && numbers && lines[index + 1..].iter().any(|line| line.prompt.is_some());
        let times = bands[index].saturating_sub(2 * usize::from(button));
        if times > 0 && !info.last && display.preferences.highlight_prompt {
            paint.rect_filled(
                Rect::from_min_size(cell.min, vec2(m.area.width(), m.cell.y)),
                0.,
                band(p, times),
            );
        }
        if info.wraps && display.preferences.show_wrap {
            // The original starts the arrow after the text when the area has no room left.
            let end = tiles.last().map_or(cell.left(), |t| {
                let wide = t.cell.flags.contains(Flags::WIDE_CHAR);
                m.rect(t.col, row, wide).right()
            });
            wraps.push(pos2(m.area.right().max(end + 7.4), y));
        }
        // A prompt that wraps folds at its last row.
        if bands[index] == 0 || info.wraps {
            if index == 0 && info.inside && numbers {
                output_line(&paint, m, y, lines, 0, None);
            }
            continue;
        }
        if !numbers {
            continue;
        }
        let Some(output) = lines[index + 1..]
            .iter()
            .position(|line| line.prompt.is_some())
        else {
            continue;
        };
        if output == 0 {
            continue;
        }
        fold_button(
            ui,
            ui.id().with(("fold", info.number)),
            fold_center(m, y),
            p.canvas,
            &mut lines[index].folded,
        );
        // A search hit or selection must never remain invisible behind a collapsed group.
        if lines[index + 1..=index + output]
            .iter()
            .any(|row| row.selected)
        {
            lines[index].folded = false;
        }
        if lines[index].folded {
            skip_to = index + output + 1;
            let col = tiles.last().map_or(0, |t| t.col + 1);
            let left = m.rect(col, row, false).left().round() + 1.;
            let width = m.cell.x * 3. + 15.;
            if left + width <= m.area.right() {
                let button =
                    Rect::from_center_size(pos2(left + width / 2., y), vec2(width, m.cell.y - 2.));
                let ink = Color32::from_gray(128);
                let shape = egui::epaint::RectShape::new(
                    button,
                    2.,
                    ink.gamma_multiply_u8(48),
                    Stroke::new(1_f32, ink),
                    StrokeKind::Middle,
                );
                paint.add(shape.with_round_to_pixels(false));
                for dot in 0..3 {
                    paint.text(
                        pos2(left + 7. + m.cell.x * dot as f32, y),
                        egui::Align2::LEFT_CENTER,
                        ".",
                        font.clone(),
                        ink,
                    );
                }
                if ui
                    .interact(
                        button,
                        ui.id().with(("unfold", info.number)),
                        Sense::click(),
                    )
                    .clicked()
                {
                    lines[index].folded = false;
                    ui.ctx().request_repaint();
                }
            }
        } else {
            output_line(&paint, m, y, lines, index + 1, Some(4.5));
        }
    }
    screen.tiles.retain_mut(|t| {
        if let Some(row) = mapping[t.row] {
            t.row = row;
            true
        } else {
            false
        }
    });
    sources.extend(lines.len()..m.rows);
    View {
        sources,
        cursor_row,
        wraps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_bands_deepen_like_the_original() {
        let layers = |line: &str, cols| {
            let text: Vec<char> = line.chars().collect();
            super::layers(&syntax::styles(&text, line.find('$')), cols)
        };
        // Counted in captures of WindTerm 2.7.
        assert_eq!(layers("test $ false", 80), [6]);
        assert_eq!(layers("test $ echo a", 80), [8]);
        assert_eq!(layers("test $ a=1", 80), [6]);
        assert_eq!(layers("test $ for i in 1; do echo a; done", 80), [12]);
        assert_eq!(
            layers(&format!("test $ echo {}", "w".repeat(160)), 75),
            [6, 1, 3]
        );
        let quoted = format!("test $ echo \"{}\" x", "s".repeat(150));
        assert_eq!(layers(&quoted, 75), [6, 0, 4]);
    }
}
