//! Line annotations use only echoed, visible grid cells. They never see keyboard events.
use super::*;
use alacritty_terminal::term::cell::{Cell, Flags};
use chrono::NaiveTime;
use std::hash::{DefaultHasher, Hash, Hasher};

fn wraps(cells: &[Cell]) -> bool {
    cells
        .last()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
}

fn prompt(cells: &[Cell]) -> Option<usize> {
    let mark = cells
        .windows(2)
        .take(128)
        .position(|pair| pair[1].c == ' ' && matches!(pair[0].c, '$' | '%' | '#' | '❯' | '>'))?;
    let hidden = cells.iter().any(|cell| cell.flags.contains(Flags::HIDDEN));
    if hidden || (cells[mark].c == '%' && mark > 0 && cells[mark - 1].c.is_ascii_digit()) {
        return None;
    }
    if cells[mark].c == '>' && !cells[..mark].iter().map(|c| c.c).eq("sftp".chars()) {
        return None;
    }
    Some(mark)
}

impl Session {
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
    signature: u64,
}

#[derive(Default)]
pub(crate) struct Lines {
    primary: Vec<Annotation>,
    alternate: Vec<Annotation>,
    pub sources: Vec<usize>,
}

impl Lines {
    // A full scrollback reuses the same physical indices. Invalidate annotations when
    // the text changes, without retaining another copy of the terminal contents.
    pub fn observe(&mut self, term: &Grid, count: usize) -> &mut [Annotation] {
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
        let mut previous = first.checked_sub(1).map(|i| lines[i]).unwrap_or_default();
        for (index, info) in lines[first..first + count].iter_mut().enumerate() {
            let line = Line(index as i32 - grid.display_offset() as i32);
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
            info.continued = previous.wraps;
            info.number = if previous.number == 0 {
                first + index + 1
            } else {
                previous.number + usize::from(!info.continued)
            };
            info.wraps = wraps(cells);
            info.prompt = if interactive || info.continued {
                None
            } else {
                prompt(cells)
            };
            previous = *info;
        }
        &mut lines[first..first + count]
    }
}
