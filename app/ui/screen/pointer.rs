use super::*;

#[derive(Default, Clone)]
struct State {
    wheel: f32,
    scrolling: bool,
    selecting: bool,
    reporting: Option<u8>,
    last: Option<(usize, usize)>,
    pressed: Option<(f64, u8, usize, usize)>,
}

pub(super) fn interact(
    ui: &Ui,
    response: &egui::Response,
    m: Metrics,
    s: &Session,
    prefs: &crate::Interface,
    hidden: bool,
) {
    let id = response.id.with("mouse");
    let mut state = ui.data_mut(|d| d.get_temp::<State>(id)).unwrap_or_default();
    let mode = if s.exited() { TermMode::NONE } else { s.mode() };
    let (pos, mods, events, wheel, down) = ui.input(|i| {
        (
            i.pointer.latest_pos(),
            i.modifiers,
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        ..
                    } => Some((*pos, *button, *pressed)),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            i.raw_scroll_delta.y,
            i.pointer.primary_down(),
        )
    });
    let reports = mode.intersects(TermMode::MOUSE_MODE) && !mods.shift;
    let modifiers = 8 * u8::from(mods.alt) + 16 * u8::from(mods.ctrl);
    let hover = response.hovered() || response.contains_pointer();
    let history = s.grid.lock().history_size();
    let cell_at = |pos| {
        let (x, row, side) = m.at(pos);
        let y = s
            .lines
            .sources
            .get(row)
            .copied()
            .unwrap_or(row)
            .min(m.rows - 1);
        (x, y, side)
    };
    let gutter = |pos: Pos2| history > 0 && pos.x >= m.area.right();
    if hover {
        let icon = if hidden {
            egui::CursorIcon::None
        } else if reports || pos.is_some_and(gutter) {
            egui::CursorIcon::Default
        } else {
            egui::CursorIcon::Text
        };
        ui.ctx().set_cursor_icon(icon);
    }
    let mut selection_finished = false;
    for (pos, button, pressed) in events {
        if pressed && (!hover || !response.rect.contains(pos)) {
            continue;
        }
        let code = match button {
            PointerButton::Primary => 0,
            PointerButton::Middle => 1,
            PointerButton::Secondary => 2,
            _ => continue,
        };
        let (x, y, side) = cell_at(pos);
        if pressed && pos.x < m.area.left() {
            continue;
        }
        let double = pressed && {
            let now = ui.input(|i| i.time);
            let delay = ui.ctx().options(|o| o.input_options.max_double_click_delay);
            let last = state.pressed.replace((now, code, x, y));
            let double = last
                .is_some_and(|(t, c, col, row)| (c, col, row) == (code, x, y) && now - t < delay);
            if double {
                state.pressed = None;
            }
            double
        };
        if pressed && code == 0 && gutter(pos) {
            state.scrolling = true;
        } else if (pressed
            && reports
            && prefs.mouse_buttons[code as usize]
            && (prefs.mouse_double || !double))
            || (!pressed && state.reporting == Some(code))
        {
            s.write(input::mouse(mode, code + modifiers, x, y, !pressed));
            state.reporting = pressed.then_some(code);
        } else if code == 0 && pressed && !(reports && double && prefs.mouse_buttons[0]) {
            let mut grid = s.grid.lock();
            let point = viewport_to_point(grid.grid().display_offset(), Point::new(y, Column(x)));
            let ty = if mods.alt {
                SelectionType::Block
            } else {
                SelectionType::Simple
            };
            if mods.shift
                && let Some(sel) = &mut grid.selection
            {
                sel.update(point, side);
            } else {
                grid.selection = Some(Selection::new(ty, point, side));
            }
            state.selecting = true;
        }
        if !pressed && code == 0 && state.selecting {
            let mut grid = s.grid.lock();
            let point = viewport_to_point(grid.grid().display_offset(), Point::new(y, Column(x)));
            if let Some(sel) = &mut grid.selection {
                sel.update(point, side);
            }
            state.selecting = false;
            selection_finished = true;
        }
    }
    if let Some(pos) = pos {
        let (x, y, side) = cell_at(pos);
        if state.scrolling && history > 0 {
            let height =
                (response.rect.height() * m.rows as f32 / (history + m.rows) as f32).max(22.);
            let progress = ((pos.y - response.rect.top() - height * 0.5)
                / (response.rect.height() - height).max(1.))
            .clamp(0., 1.);
            let mut t = s.grid.lock();
            let offset = t.grid().display_offset();
            t.scroll_display(Scroll::Delta(
                ((1. - progress) * history as f32) as i32 - offset as i32,
            ));
        } else if (hover || state.reporting.is_some())
            && reports
            && prefs.mouse_move
            && state.last != Some((x, y))
            && (mode.contains(TermMode::MOUSE_MOTION)
                || (state.reporting.is_some() && mode.contains(TermMode::MOUSE_DRAG)))
        {
            s.write(input::mouse(
                mode,
                32 + modifiers + state.reporting.unwrap_or(3),
                x,
                y,
                false,
            ));
        } else if !reports && (response.triple_clicked() || response.double_clicked()) {
            let mut grid = s.grid.lock();
            let point = viewport_to_point(grid.grid().display_offset(), Point::new(y, Column(x)));
            let ty = if response.triple_clicked() {
                SelectionType::Lines
            } else {
                SelectionType::Semantic
            };
            grid.selection = Some(Selection::new(ty, point, side));
        } else if state.selecting && down {
            let scroll = if pos.y < response.rect.top() {
                1
            } else if pos.y > response.rect.bottom() {
                -1
            } else {
                0
            };
            if scroll != 0 {
                ui.ctx().request_repaint_after(Duration::from_millis(45));
            }
            let mut grid = s.grid.lock();
            if scroll != 0 {
                grid.scroll_display(Scroll::Delta(scroll));
            }
            let point = viewport_to_point(grid.grid().display_offset(), Point::new(y, Column(x)));
            if let Some(sel) = &mut grid.selection {
                sel.update(point, side);
            }
        }
        state.last = Some((x, y));
        if hover && wheel != 0. {
            state.wheel += wheel / m.cell.y;
            let lines = state.wheel.trunc().clamp(-60., 60.) as i32;
            state.wheel = state.wheel.fract();
            if reports && prefs.mouse_wheel {
                let code = if lines > 0 { 64 } else { 65 };
                let seq = input::mouse(mode, code + modifiers, x, y, false);
                s.write(seq.repeat(lines.unsigned_abs() as usize));
            } else if !reports
                && !mods.shift
                && mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL)
            {
                let key = if lines > 0 {
                    egui::Key::ArrowUp
                } else {
                    egui::Key::ArrowDown
                };
                s.write(
                    input::key(key, egui::Modifiers::NONE, mode)
                        .repeat(lines.unsigned_abs() as usize),
                );
            } else if lines != 0 {
                s.grid.lock().scroll_display(Scroll::Delta(lines));
            }
        }
    }
    // Double and triple clicks replace the provisional drag with a word or line.
    if selection_finished
        && prefs.local_copy
        && let Some(selection) = s.copy()
    {
        ui.ctx().copy_text(selection);
    }
    if !down {
        state.scrolling = false;
        state.selecting = false;
    }
    ui.data_mut(|d| d.insert_temp(id, state));
}
