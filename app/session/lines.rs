//! Line annotations use only echoed, visible grid cells. They never see keyboard events.
use super::*;
use alacritty_terminal::term::{
    TermDamage,
    cell::{Cell, Flags},
};
use chrono::NaiveTime;
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) fn wraps(cells: &[Cell]) -> bool {
    cells
        .last()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
}

/// cmd.exe prints its directory and no space, as in C:\Users>dir.
fn is_cmd(cells: &[Cell]) -> bool {
    matches!(cells, [drive, colon, slash, ..]
        if drive.c.is_ascii_uppercase() && (colon.c, slash.c) == (':', '\\'))
}

/// Where the input starts after a familiar prompt.
pub(super) fn input_column(cells: &[Cell]) -> Option<usize> {
    Some(prompt(cells)? + if is_cmd(cells) { 1 } else { 2 })
}

fn prompt(cells: &[Cell]) -> Option<usize> {
    let hidden = cells.iter().any(|cell| cell.flags.contains(Flags::HIDDEN));
    if is_cmd(cells) {
        return cells.iter().position(|c| c.c == '>').filter(|_| !hidden);
    }
    let mark = cells
        .windows(2)
        .take(128)
        .position(|pair| pair[1].c == ' ' && matches!(pair[0].c, '$' | '%' | '#' | '❯' | '>'))?;
    if hidden || (cells[mark].c == '%' && mark > 0 && cells[mark - 1].c.is_ascii_digit()) {
        return None;
    }
    if cells[mark].c == '>' {
        let text: String = cells[..mark].iter().map(|c| c.c).collect();
        if text != "sftp" && !text.starts_with("PS ") {
            return None;
        }
    }
    // psql: `name=#`, and `name-#` or `name(#` for a continued statement.
    if cells[mark].c == '#' && mark > 0 && matches!(cells[mark - 1].c, '=' | '-' | '(' | '\'') {
        return None;
    }
    Some(mark)
}

impl Session {
    /// Resolve the command above a clicked output row, or at the keyboard cursor.
    /// Only use echoed cells, never the input buffer or concealed text.
    pub fn command_at(&self, row: Option<i32>, select: bool) -> Option<String> {
        let mut t = self.grid.lock();
        if t.mode().contains(TermMode::ALT_SCREEN) {
            return None;
        }
        let grid = t.grid();
        let cursor = grid.cursor.point.line.0;
        let limit = row.unwrap_or(cursor).min(cursor);
        let top = t.topmost_line().0;
        // Bound work under the grid lock just like the command outline.
        let first = (top.max(limit.saturating_sub(200))..=limit)
            .rev()
            .find(|&n| {
                (n == top || !wraps(&grid[Line(n - 1)][..]))
                    && input_column(&grid[Line(n)][..]).is_some()
            })?;
        let col = input_column(&grid[Line(first)][..])?;
        let mut last = first;
        loop {
            let cells = &grid[Line(last)][..];
            if cells.iter().any(|c| c.flags.contains(Flags::HIDDEN)) {
                return None;
            }
            if last >= cursor || !wraps(cells) {
                break;
            }
            last += 1;
        }
        let start = Point::new(
            Line(first + (col / t.columns()) as i32),
            Column(col % t.columns()),
        );
        let end_col = grid[Line(last)][..]
            .iter()
            .rposition(|c| c.c != ' ' || c.flags.contains(Flags::WIDE_CHAR_SPACER))?;
        let end = Point::new(Line(last), Column(end_col));
        if end < start {
            return None;
        }
        let text = t.bounds_to_string(start, end);
        if select {
            let mut selection = Selection::new(SelectionType::Simple, start, Side::Left);
            selection.update(end, Side::Right);
            t.selection = Some(selection);
        }
        Some(text)
    }

    // Reconstruct a bounded list from scrollback, joining soft wraps and ignoring concealed text.
    pub fn commands(&self) -> Vec<(Line, String)> {
        let term = self.grid.lock();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return Vec::new();
        }
        let cursor = term.grid().cursor.point.line.0;
        let mut lines = Vec::new();
        let mut n = term.topmost_line().0.max(cursor - 200);
        while n < cursor {
            let start = Line(n);
            let cells = &term.grid()[start][..];
            let Some(marker) = prompt(cells) else {
                n += 1;
                continue;
            };
            let mut command = String::new();
            let mut hidden = false;
            loop {
                let cells = &term.grid()[Line(n)][..];
                let first = if Line(n) == start { marker + 1 } else { 0 };
                for cell in &cells[first..] {
                    if cell.flags.contains(Flags::HIDDEN) {
                        hidden = true;
                        break;
                    }
                    if !cell
                        .flags
                        .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
                        && command.len() < 1024
                    {
                        command.push(cell.c);
                        if let Some(extra) = cell.zerowidth() {
                            command.extend(extra);
                        }
                    }
                }
                n += 1;
                if !wraps(cells) || n >= cursor {
                    hidden |= n == cursor && wraps(cells);
                    break;
                }
            }
            let value = command.trim();
            if !hidden && !value.is_empty() {
                lines.push((start, value.into()));
            }
        }
        lines.push((Line(cursor), "...".into()));
        lines
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Annotation {
    pub time: NaiveTime,
    pub number: usize,
    pub continued: bool,
    pub wraps: bool,
    pub prompt: Option<usize>,
    pub folded: bool,
    pub selected: bool,
    /// Drawn by a full-screen program, not by a shell.
    pub plain: bool,
    /// Not a prompt, in a session that has shown one.
    pub inside: bool,
    /// Nothing was ever written below this line.
    pub last: bool,
    signature: u64,
}

#[derive(Default)]
struct RowNumbers {
    history: usize,
    first: usize,
    viewport: usize,
    screen: usize,
}

#[derive(Default)]
pub(crate) struct Lines {
    primary: Vec<Annotation>,
    alternate: Vec<Annotation>,
    numbers: RowNumbers,
    pub sources: Vec<usize>,
    pub cursor: (usize, usize),
    /// The lowest row of the screen that the cursor has reached.
    reach: i32,
    prompted: bool,
}

impl Lines {
    // Keep the times of the lines still on screen when the scrollback goes away.
    pub fn drop_history(&mut self, count: usize) {
        self.primary.drain(..count.min(self.primary.len()));
    }

    // A full scrollback reuses the same physical indices. Invalidate annotations when
    // the text changes, without retaining another copy of the terminal contents.
    pub fn observe(&mut self, term: &mut Grid, count: usize) -> &mut [Annotation] {
        let full = matches!(term.damage(), TermDamage::Full);
        term.reset_damage();
        let alt = term.mode().contains(TermMode::ALT_SCREEN);
        let interactive = alt || term.mode().intersects(TermMode::MOUSE_MODE);
        let grid = term.grid();
        let selection = term
            .selection
            .as_ref()
            .and_then(|selection| selection.to_range(term));
        let history = grid.history_size();
        let first = history - grid.display_offset();
        let now = chrono::Local::now().time();
        let lines = if alt {
            &mut self.alternate
        } else {
            self.alternate.clear();
            &mut self.primary
        };
        lines.resize(history + grid.screen_lines(), Annotation::default());
        // Resizing reflows even rows outside the viewport. Read the actual wrap
        // boundaries, never the annotations that occupied those indices before.
        let top = term.topmost_line().0;
        let start = -(grid.display_offset() as i32);
        let ends = |from: i32, to: i32| (from..to).filter(|&i| !wraps(&grid[Line(i)][..])).count();
        // Alacritty marks scrolling, screen switches and reflows as full damage.
        // A caret blink or an ordinary keystroke only needs the live screen.
        if full
            || self.numbers.history != history
            || self.numbers.first != first
            || self.numbers.viewport == 0
        {
            let viewport = 1 + ends(top, start);
            self.numbers = RowNumbers {
                history,
                first,
                viewport,
                screen: viewport + ends(start, 0),
            };
        }
        let mut number = self.numbers.viewport;
        let mut continued = start > top && wraps(&grid[Line(start - 1)][..]);
        let cursor = grid.cursor.point;
        self.cursor = (
            self.numbers.screen + ends(0, cursor.line.0),
            cursor.column.0,
        );
        if !interactive {
            self.reach = self
                .reach
                .max(cursor.line.0)
                .min(grid.screen_lines() as i32 - 1);
        }
        for (index, info) in lines[first..first + count].iter_mut().enumerate() {
            let line = Line(start + index as i32);
            let cells = &grid[line][..];
            info.selected =
                selection.is_some_and(|range| range.start.line <= line && line <= range.end.line);
            let mut hash = DefaultHasher::new();
            for cell in cells {
                cell.c.hash(&mut hash);
            }
            let signature = hash.finish();
            if info.number == 0 || info.signature != signature {
                info.time = now;
                info.folded = false;
                info.signature = signature;
            }
            info.continued = continued;
            info.number = number;
            info.wraps = wraps(cells);
            info.plain = interactive;
            info.last = line.0 >= self.reach;
            info.prompt = if interactive || info.continued {
                None
            } else {
                prompt(cells)
            };
            info.inside = self.prompted && !interactive && info.prompt.is_none();
            self.prompted |= info.prompt.is_some();
            continued = info.wraps;
            number += usize::from(!continued);
        }
        &mut lines[first..first + count]
    }
}
