//! Decide whether the cursor sits in an editable shell line, using only echoed
//! cells and the state of the terminal device. Keystrokes are never inspected,
//! so a password that is not echoed cannot be seen here.
use super::{
    lines::{input_column, wraps},
    marks::Phase,
    *,
};
use alacritty_terminal::term::cell::{Cell, Flags};
#[cfg(unix)]
use rustix::termios::{LocalModes, tcgetattr, tcgetpgrp};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Input {
    pub text: String,
    /// The cursor is after the last character and nothing else follows it.
    pub at_end: bool,
    /// The shell reported this prompt, so it is more than a familiar looking line.
    pub confirmed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Console {
    Line(Input),
    /// A program owns the terminal, or a command is still running.
    Busy,
    /// The line editor holds something that cannot be read reliably.
    Editing,
    Unknown,
}

/// The local shell behind this PTY. An SSH client says nothing about the far end.
#[cfg(unix)]
pub(super) struct Foreground {
    pub tty: std::fs::File,
    pub pid: i32,
}

/// A pseudoconsole does not tell which program is reading from it.
#[cfg(windows)]
pub(super) enum Foreground {}

#[cfg(windows)]
impl Foreground {
    fn edits_line(&self) -> bool {
        match *self {}
    }
}

#[cfg(unix)]
impl Foreground {
    // Line editors turn canonical input off. `read -s`, sudo and ssh password
    // prompts either keep it on or belong to a different process group.
    fn edits_line(&self) -> bool {
        tcgetpgrp(&self.tty).is_ok_and(|group| group.as_raw_nonzero().get() == self.pid)
            && tcgetattr(&self.tty).is_ok_and(|tty| !tty.local_modes.contains(LocalModes::ICANON))
    }
}

fn push(cells: &[Cell], text: &mut String) -> bool {
    for cell in cells {
        if cell.flags.contains(Flags::HIDDEN) {
            return false;
        }
        if !cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            text.push(cell.c);
            if let Some(extra) = cell.zerowidth() {
                text.extend(extra);
            }
        }
    }
    true
}

impl Session {
    pub(crate) fn console(&self) -> Console {
        self.read_console().unwrap_or(Console::Unknown)
    }

    fn read_console(&self) -> Option<Console> {
        if self.exited() {
            return Some(Console::Busy);
        }
        let term = self.grid.lock();
        if term.mode().contains(TermMode::ALT_SCREEN)
            || term.mode().intersects(TermMode::MOUSE_MODE)
            || self.foreground.as_ref().is_some_and(|f| !f.edits_line())
        {
            return Some(Console::Busy);
        }
        let marks = self.marks.lock().unwrap();
        if marks.phase == Phase::Running {
            // Without a local shell to inspect, the mark may be stale: a nested
            // remote shell can end without telling us.
            return self.foreground.is_some().then_some(Console::Busy);
        }
        let grid = term.grid();
        let cursor = grid.cursor.point;
        if grid.cursor.input_needs_wrap {
            return None;
        }
        let mut start = cursor.line;
        while start > term.topmost_line()
            && cursor.line - start < 40
            && wraps(&grid[start - 1i32][..])
        {
            start -= 1i32;
        }
        let row = &grid[cursor.line][..];
        let first = &grid[start][..];
        let blank = |cells: &[Cell]| cells.iter().all(|c| c.c == ' ');
        let from = |column: usize| {
            let mut text = String::new();
            let mut line = start;
            let mut column = column;
            while line < cursor.line {
                if !push(grid[line][..].get(column..)?, &mut text) {
                    return None;
                }
                column = 0;
                line += 1i32;
            }
            push(row.get(column..cursor.column.0)?, &mut text).then_some(text)
        };
        let input = match &marks.report {
            Some(report) => {
                let Some(report) = report else {
                    return Some(Console::Editing);
                };
                // The report precedes the redraw it describes.
                if report.at_end && !from(0)?.ends_with(&report.text) {
                    return Some(Console::Editing);
                }
                Input {
                    text: report.text.clone(),
                    at_end: report.at_end,
                    confirmed: true,
                }
            }
            None => {
                let column = match marks.column {
                    // The rows differ when the prompt wraps or the screen has moved.
                    Some((row, column)) if start.0 == row as i32 => column,
                    Some(_) => return None,
                    None => input_column(first)?,
                };
                let text = from(column)?;
                // Readline replaces the prompt during a history search.
                if text.contains("i-search)") {
                    return None;
                }
                let next = cursor.line + 1i32;
                Input {
                    text,
                    at_end: blank(&row[cursor.column.0..])
                        && (!wraps(row) || next > term.bottommost_line() || blank(&grid[next][..])),
                    confirmed: marks.phase != Phase::Unknown,
                }
            }
        };
        Some(Console::Line(input))
    }

    pub(crate) fn directory(&self) -> Option<String> {
        self.marks.lock().unwrap().directory.clone()
    }

    pub(crate) fn last_exit(&self) -> Option<i32> {
        self.marks.lock().unwrap().exit
    }

    /// The most recent visible output, for a request the user explicitly attached it to.
    pub(crate) fn recent_output(&self, rows: i32) -> String {
        self.output_rows(rows + 1, true).0
    }

    /// Redact whole logical lines with context before cropping to the requested
    /// screen rows. Neither the context nor the line being typed is returned.
    pub(crate) fn completed_output(
        &self,
        rows: u16,
        redact: impl FnOnce(String) -> String,
    ) -> String {
        let (text, skip) = self.output_rows(i32::from(rows), false);
        redact(text)
            .split('\n')
            .skip(skip)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn output_rows(&self, rows: i32, include_cursor: bool) -> (String, usize) {
        let term = self.grid.lock();
        if term.mode().contains(TermMode::ALT_SCREEN) {
            return Default::default();
        }
        let mut end = term.grid().cursor.point.line;
        let top = term.topmost_line();
        if !include_cursor {
            let cursor = end;
            while end > top && wraps(&term.grid()[end - 1i32][..]) {
                end -= 1i32;
                if cursor - end > 100 {
                    return Default::default();
                }
            }
            end -= 1i32;
        }
        let mut line = top.max(end - (rows - 1));
        // A cropped prefix might include the label that identifies a secret.
        if !include_cursor {
            while line > top && line <= end && wraps(&term.grid()[line - 1i32][..]) {
                line += 1i32;
            }
        }
        if line > end {
            return Default::default();
        }
        let first = line;
        if !include_cursor {
            // A PEM header can be outside the requested range while the footer
            // is still being printed. Bound the lookback even for huge histories.
            line = top.max(first - 128i32);
        }
        let mut skip = 0;
        let mut text = String::new();
        while line <= end {
            let cells = &term.grid()[line][..];
            let mut row = String::new();
            if push(cells, &mut row) {
                text.push_str(if wraps(cells) { &row } else { row.trim_end() });
            }
            if !wraps(cells) {
                text.push('\n');
                if line < first {
                    skip += 1;
                }
            }
            line += 1i32;
        }
        (text.trim_end().into(), skip)
    }
}
