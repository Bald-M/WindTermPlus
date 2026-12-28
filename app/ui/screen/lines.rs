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
            for (n, part) in inks.chunks(cols).enumerate() {
                let runs = part.chunk_by(|a, b| a == b).count();
                let open = part.last().is_some_and(Option::is_some);
                bands[row + n] = runs + 1 + usize::from(open);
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
fn wrap_symbol(paint: &egui::Painter, at: Pos2) {
    let stroke = Stroke::new(0.8_f32, hex(0x00a0c0));
    let line = |points: &[(f32, f32)]| {
        let points = points.iter().map(|&(x, y)| at + vec2(x, y)).collect();
        paint.add(egui::Shape::line(points, stroke));
    };
    line(&[(-7., -3.), (-2.7, -3.), (-2.7, 3.4), (-7., 3.4)]);
    line(&[(-4.2, -0.2), (-7., 3.4), (-4.2, 7.)]);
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
    let x = m.area.left() - m.cell.x * 1.65;
    let end = lines[first..].iter().position(|line| line.prompt.is_some());
    let rows = end.unwrap_or(lines.len() - first) + first;
    let row = |n: usize| y + m.cell.y * n as f32;
    let (top, base) = match button {
        Some(below) => (y + below, first - 1),
        None => (y - m.cell.y / 2., 0),
    };
    let bottom = if end.is_some() {
        row(rows - 1 - base) + 0.5
    } else {
        row(rows - 1 - base) + m.cell.y / 2.
    };
    let stem = Rect::from_min_max(pos2(x - 0.5, top), pos2(x + 0.5, bottom));
    paint.rect_filled(stem, 0., ink);
    if end.is_some() {
        let foot = Rect::from_min_max(pos2(x + 0.5, bottom - 1.), pos2(x + 3., bottom));
        paint.rect_filled(foot, 0., ink);
    }
}

fn fold_button(ui: &mut Ui, id: egui::Id, at: Pos2, folded: &mut bool) {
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
    paint.rect_stroke(r, 0., Stroke::new(1_f32, color), StrokeKind::Inside);
    paint.hline(at.x - 3. ..=at.x + 3., at.y, Stroke::new(1_f32, color));
    if *folded {
        paint.vline(at.x, at.y - 3. ..=at.y + 3., Stroke::new(1_f32, color));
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
    let font = FontId::new(display.font_size, crate::ui::theme::terminal_family());
    let cursor = screen.cursor.point.line.0 + screen.offset as i32;
    let mut cursor_row = cursor;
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
            paint.text(
                pos2(m.area.left() - m.cell.x * 2.6, y),
                egui::Align2::RIGHT_CENTER,
                label,
                font.clone(),
                if active { hex(0xff008f) } else { hex(0x2b91af) },
            );
        }
        // The last line of the buffer has no end yet, so its prompt is still open.
        if bands[index] > 0 && !info.last && display.preferences.highlight_prompt {
            paint.rect_filled(
                Rect::from_min_size(cell.min, vec2(m.area.width(), m.cell.y)),
                0.,
                band(p, bands[index]),
            );
        }
        if info.wraps && display.preferences.show_wrap {
            wrap_symbol(&paint, pos2(m.area.right(), y));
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
        let at = pos2(m.area.left() - m.cell.x * 1.65, y);
        fold_button(
            ui,
            ui.id().with(("fold", info.number)),
            at,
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
            let left = m.rect(col, row, false).left();
            if left + 39. <= m.area.right() {
                let button = Rect::from_center_size(pos2(left + 19.5, y), vec2(39., m.cell.y - 2.));
                paint.rect(
                    button,
                    3.,
                    p.field,
                    Stroke::new(1_f32, p.muted),
                    StrokeKind::Inside,
                );
                paint.text(
                    button.center(),
                    egui::Align2::CENTER_CENTER,
                    "…",
                    font.clone(),
                    p.text,
                );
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
    }
}
