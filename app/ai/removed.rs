//! Names that a command removed, so that predictions stop offering them. This is
//! read from the terminal alone, because remote files cannot be checked.
use super::history::names;
use std::collections::HashSet;

/// Prompt endings that may precede a command on a screen line.
const PROMPTS: [&str; 6] = ["# ", "$ ", "% ", "> ", "❯ ", "➜ "];
const MISSING: [&str; 2] = [": No such file or directory", ": 没有那个文件或目录"];
/// The same message with the name at the end, as zsh prints it.
const MISSING_NAME: &str = "no such file or directory: ";
const QUOTES: [char; 5] = ['\'', '"', '‘', '’', '`'];

#[derive(Default)]
pub(crate) struct Removed<'a> {
    /// Removed names, possibly with one `*`.
    patterns: Vec<&'a str>,
    /// Names that showed up again after their removal.
    present: HashSet<&'a str>,
}

impl<'a> Removed<'a> {
    /// `output` in screen order, and `commands` that ran before it, latest first.
    pub fn new(output: &'a str, commands: impl Iterator<Item = &'a str>) -> Self {
        let mut removed = Self::default();
        for line in output.lines().rev() {
            let command = PROMPTS
                .iter()
                .filter_map(|end| line.find(end).map(|at| &line[at + end.len()..]))
                .max_by_key(|command| command.len());
            match command.map(taken).filter(|names| !names.is_empty()) {
                Some(names) => removed.patterns.extend(names),
                None => match reported(line) {
                    Some(name) => removed.patterns.push(name),
                    None => removed.see(line),
                },
            }
        }
        for command in commands {
            let names = taken(command);
            if names.is_empty() {
                removed.see(command);
            } else {
                removed.patterns.extend(names);
            }
        }
        removed
    }

    // Lines are read backwards: a name is back if it is met
    // before the command that removed it.
    fn see(&mut self, line: &'a str) {
        for name in names(line).map(plain) {
            if !self.patterns.iter().any(|p| matches(p, name)) {
                self.present.insert(name);
            }
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        let name = plain(name);
        !self.present.contains(name) && self.patterns.iter().any(|p| matches(p, name))
    }

    /// Whether `command` works on a file that is gone. Commands that may create
    /// their arguments, and unknown ones, are never stale.
    pub fn stale(&self, command: &str) -> bool {
        let Some((program, mut arguments)) = simple(command) else {
            return false;
        };
        match program {
            "rm" | "rmdir" | "unlink" | "cat" | "less" | "more" | "head" | "tail" | "ls" | "ll"
            | "stat" | "file" | "chmod" | "chown" | "cd" | "du" | "wc" | "source" | "bat" => (),
            "mv" | "cp" => {
                arguments.pop();
            }
            _ => return false,
        }
        arguments.iter().any(|name| self.contains(name))
    }
}

fn plain(name: &str) -> &str {
    name.trim_start_matches("./").trim_end_matches('/')
}

/// The program and its arguments, unless the line combines several commands.
fn simple(command: &str) -> Option<(&str, Vec<&str>)> {
    if command.contains(['|', '&', ';', '<', '>', '$', '\\']) {
        return None;
    }
    let mut words = command.split_whitespace().skip_while(|w| *w == "sudo");
    let program = words.next()?;
    let arguments = words
        .filter(|w| !w.starts_with('-'))
        .map(|w| plain(w.trim_matches(QUOTES)))
        .filter(|w| !w.is_empty())
        .collect();
    Some((program, arguments))
}

/// The names that `command` removes.
fn taken(command: &str) -> Vec<&str> {
    match simple(command) {
        Some(("rm" | "rmdir" | "unlink", names)) => names,
        Some(("mv", mut names)) => {
            names.pop();
            names
        }
        _ => Vec::new(),
    }
}

/// A name that a program says is removed or missing.
fn reported(line: &str) -> Option<&str> {
    let line = line.trim_end();
    let text = if let Some((_, name)) = line.split_once(MISSING_NAME) {
        name
    } else if let Some(text) = MISSING.iter().find_map(|end| line.strip_suffix(end)) {
        text
    } else if line.starts_with("removed ") {
        line
    } else if line.starts_with("rm:") || line.starts_with("rm：") {
        // The answer to `rm -i` is echoed after the question.
        let (question, answer) = line.rsplit_once(['?', '？'])?;
        answer.trim().starts_with(['y', 'Y']).then_some(question)?
    } else {
        return None;
    };
    let name = text.split_whitespace().next_back()?;
    Some(plain(name.trim_matches(QUOTES))).filter(|name| !name.is_empty())
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        Some((start, end)) => {
            name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end)
        }
        // A directory takes everything below it along.
        None => name
            .strip_prefix(pattern)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
    }
}
