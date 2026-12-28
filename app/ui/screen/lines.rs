use super::*;
use crate::session::lines::Annotation;

// Tint only default foreground cells. Explicit SGR colors, selected cells and
// inverse video remain under the control of the terminal and the application.
fn highlight(tiles: &mut [Tile], marker: usize, p: Palette) {
    let mut last = marker;
    let mut first = true;
    let mut in_word = false;
    let mut color = None;
    for tile in tiles.iter_mut().filter(|t| t.col >= marker) {
        if tile.col == marker {
            color = Some(if p.dark { 0xf92672 } else { 0xc4265e });
        } else if tile.cell.c == ' ' {
            in_word = false;
            continue;
        } else if !in_word || tile.col > last + 1 {
            color = if first {
                Some(if p.dark { 0x66d9ef } else { 0x007acc })
            } else if tile.cell.c == '-' {
                Some(if p.dark { 0xfd971f } else { 0xad5300 })
            } else {
                None
            };
            first = false;
            in_word = true;
        }
        last = tile.col + usize::from(tile.cell.flags.contains(Flags::WIDE_CHAR));
        if let Some(color) = color
            && tile.cell.fg == Color::Named(NamedColor::Foreground)
            && tile.fg == p.foreground
            && !tile.cell.flags.intersects(Flags::INVERSE | Flags::DIM)
        {
            tile.fg = hex(color);
        }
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
    live: bool,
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
        let active = index as i32 == cursor && live;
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
        if info.wraps && display.preferences.show_wrap {
            paint.text(
                pos2(m.area.right() + 4.5, y),
                egui::Align2::CENTER_CENTER,
                "↴",
                FontId::monospace(font.size.min(13.)),
                hex(0x2b91af),
            );
        }
        let Some(marker) = info.prompt else { continue };
        highlight(tiles, marker, p);
        if !active && display.preferences.highlight_prompt {
            paint.rect_filled(
                Rect::from_min_size(cell.min, vec2(m.area.width(), m.cell.y)),
                0.,
                if p.dark { hex(0x262626) } else { hex(0xf5f5f5) },
            );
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
        if output == 0 || info.wraps {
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
            let bottom = y + output as f32 * m.cell.y;
            let stroke = Stroke::new(1_f32, hex(0x909090));
            paint.vline(at.x, y + 4. ..=bottom, stroke);
            paint.hline(at.x..=at.x + 3., bottom, stroke);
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
