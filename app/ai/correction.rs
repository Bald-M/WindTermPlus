//! Spell checking needs byte ranges in the original line. Leave complex shell
//! syntax alone rather than guessing which words are commands.
use super::{AiSettings, history, safety};
use std::{collections::HashSet, ops::Range};

#[derive(Debug)]
pub(crate) struct Issue {
    pub range: Range<usize>,
    pub replacement: Option<String>,
    pub tab: bool,
    pub subcommand: bool,
    pub option: bool,
}

impl Issue {
    pub fn apply(&self, text: &str, cursor: usize) -> Option<(String, usize)> {
        let replacement = self.replacement.as_deref()?;
        let mut line = text.to_owned();
        line.replace_range(self.range.clone(), replacement);
        let point = if cursor >= self.range.end {
            cursor - self.range.len() + replacement.len()
        } else if cursor > self.range.start {
            self.range.start + replacement.len()
        } else {
            cursor
        };
        Some((line, point))
    }
}

const COMMON: &str = "awk bash brew cargo cat chmod chown curl cut date diff docker echo env export find git grep gzip head helm history java journalctl kill kubectl less make mkdir more nano node npm openssl perl ping pip pip3 podman python python3 rg rsync scp sed sftp sleep sort source ssh stat systemctl tail tar tee top touch uname uniq unzip vim wget which xargs yarn zip zsh";

fn subcommands(command: &str) -> &'static str {
    match command {
        "git" => {
            "add bisect blame branch checkout cherry-pick clean clone commit config diff fetch grep init log merge mv pull push rebase remote reset restore revert rm show stage stash status switch tag worktree"
        }
        "docker" | "podman" => {
            "build compose container exec images inspect kill login logs network ps pull push restart run start stats stop tag top volume"
        }
        "kubectl" => {
            "apply config create delete describe edit exec explain get logs port-forward rollout scale set top version"
        }
        "cargo" => {
            "add build check clean clippy doc fetch fmt install new publish run test tree update"
        }
        "npm" | "yarn" => "add build init install publish run start stop test uninstall update",
        "systemctl" => "daemon-reload disable enable reload restart start status stop",
        _ => "",
    }
}

// Restricted Damerau–Levenshtein with adjacent transpositions. Inputs are
// literal ASCII command names, never unbounded shell arguments.
fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut prior = [0; 33];
    let mut last = std::array::from_fn::<_, 33, _>(|i| i);
    let mut row = prior;
    for (i, &x) in a.iter().enumerate() {
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let n = (last[j + 1].min(row[j]) + 1).min(last[j] + usize::from(x != y));
            row[j + 1] = if i > 0 && j > 0 && a[i - 1] == y && b[j - 1] == x {
                n.min(prior[j - 1] + 1)
            } else {
                n
            };
        }
        prior = last;
        last = row;
    }
    last[b.len()]
}

// Credential checks must work even when interactive corrections are disabled.
pub(super) fn similar_name(word: &str, name: &str) -> bool {
    let limit = if word.len() >= 6 { 2 } else { 1 };
    name.len() <= 32 && word.len().abs_diff(name.len()) <= limit && distance(word, name) <= limit
}

fn literal(name: &str) -> bool {
    (3..=32).contains(&name.len())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

/// Unquoted control operators split commands. Keep quoting and escapes in
/// each word so nonliteral names can never match a dictionary entry.
fn commands(line: &str) -> Option<Vec<Vec<Range<usize>>>> {
    let mut result = Vec::new();
    let mut words = Vec::new();
    let mut start = None;
    let mut quote = None;
    let mut chars = line.char_indices();
    while let Some((i, c)) = chars.next() {
        if quote == Some(c) {
            quote = None;
        } else if c == '\\' && quote != Some('\'') {
            start.get_or_insert(i);
            chars.next()?;
        } else if quote.is_some() {
            continue;
        } else if matches!(c, '\'' | '"') {
            start.get_or_insert(i);
            quote = Some(c);
        } else if matches!(c, ' ' | ';' | '|' | '&') {
            if let Some(at) = start.take() {
                words.push(at..i);
            }
            if c != ' ' && !words.is_empty() {
                result.push(std::mem::take(&mut words));
            }
        } else if matches!(c, '(' | ')' | '<' | '>' | '{' | '}' | '\x60')
            || (c == '#' && start.is_none())
        {
            return None;
        } else {
            start.get_or_insert(i);
        }
    }
    if quote.is_some() {
        return None;
    }
    if let Some(at) = start {
        words.push(at..line.len());
    }
    if !words.is_empty() {
        result.push(words);
    }
    Some(result)
}

fn nearest<'a>(
    word: &str,
    choices: impl Iterator<Item = &'a str>,
    limit: usize,
) -> Option<&'a str> {
    let mut best = None;
    let mut score = limit + 1;
    for name in choices {
        if !literal(name) || name.len().abs_diff(word.len()) > limit {
            continue;
        }
        let d = distance(word, name);
        if d < score {
            best = Some(name);
            score = d;
        } else if d == score {
            best = None;
        }
    }
    best
}

struct Dictionary<'a> {
    cfg: &'a AiSettings,
    commands: HashSet<&'a str>,
    aliases: HashSet<&'a str>,
}

impl Dictionary<'_> {
    fn ignored(&self, word: &str) -> bool {
        self.cfg
            .ignored_commands
            .split(|c: char| c == ',' || c.is_whitespace())
            .any(|w| w == word)
    }

    // A subcommand can also be an external tool, e.g. git-foo. Prefer the
    // shell's own completion for any known prefix and any argument position.
    fn spelling(&self, word: &str, parent: Option<&str>) -> Option<(&str, bool)> {
        if !literal(word) || word.starts_with('-') || self.ignored(word) {
            return None;
        }
        let choices = parent.map_or(COMMON, subcommands);
        if choices.is_empty() || choices.split_whitespace().any(|w| w.starts_with(word)) {
            return None;
        }
        let name = parent.map_or_else(|| word.to_string(), |p| format!("{p}-{word}"));
        if self.commands.contains(name.as_str()) || self.aliases.contains(name.as_str()) {
            return None;
        }
        let prefix = self
            .commands
            .iter()
            .chain(&self.aliases)
            .any(|w| w.starts_with(&name));
        let sensitivity = self.cfg.correction_sensitivity;
        if sensitivity == 0 && (word.len() < 4 || prefix) {
            return None;
        }
        let limit = if sensitivity == 2 && word.len() >= 6 {
            2
        } else {
            1
        };
        if let Some(right) = nearest(word, choices.split_whitespace(), limit) {
            let target = parent.unwrap_or(right);
            // Tool-specific vocabularies are incomplete. Only suggest Tab for
            // long subcommands with a missing letter or an adjacent swap.
            let unambiguous = parent.is_none()
                || (right.len() >= 6
                    && (word.len() < right.len()
                        || word
                            .bytes()
                            .zip(right.bytes())
                            .filter(|(a, b)| a != b)
                            .count()
                            == 2));
            let tab = self.cfg.correction_tab
                && unambiguous
                && !prefix
                && self.commands.contains(target)
                && !self.aliases.contains(target)
                && distance(word, right) == 1;
            return Some((right, tab));
        }
        // Session-specific names are less predictable. Offer them by click only.
        if parent.is_some() || word.len() < 5 || prefix || sensitivity == 0 {
            return None;
        }
        let choices = self
            .commands
            .iter()
            .copied()
            .filter(|n| n.starts_with(&word[..1]));
        nearest(word, choices, 1).map(|name| (name, false))
    }
}

fn option_issue(line: &str, command: &str, args: &[Range<usize>]) -> Option<Issue> {
    let choices = match command {
        "docker" | "podman" if args.first().is_some_and(|r| &line[r.clone()] == "ps") => {
            "--all --filter --format --latest --quiet --size"
        }
        "grep" => "--ignore-case --line-number --invert-match --recursive --extended-regexp",
        "sort" => "--reverse --numeric-sort --key --unique --stable",
        "ls" => "--all --almost-all --human-readable --recursive",
        _ => return None,
    };
    for range in args {
        let word = &line[range.clone()];
        if word == "--" {
            break;
        }
        let missing =
            command == "sort" && args.last() == Some(range) && matches!(word, "-k" | "--key");
        let replacement = if missing {
            None
        } else if literal(word)
            && word.starts_with("--")
            && !choices.split_whitespace().any(|w| w == word)
            && let Some(right) = nearest(word, choices.split_whitespace(), 1)
        {
            Some(right.into())
        } else {
            continue;
        };
        return Some(Issue {
            range: range.clone(),
            replacement,
            tab: false,
            subcommand: false,
            option: true,
        });
    }
    None
}

pub(crate) fn find(line: &str, cursor: usize, names: [&str; 2], cfg: &AiSettings) -> Option<Issue> {
    if !cfg.spell_check || !history::keep(line) {
        return None;
    }
    let commands = commands(line)?;
    let dictionary = Dictionary {
        cfg,
        commands: names[0].split_ascii_whitespace().collect(),
        aliases: names[1].split_ascii_whitespace().collect(),
    };
    let mut found = None;
    for words in commands.iter().take(16) {
        let mut args = words.as_slice();
        while let Some((first, rest)) = args.split_first()
            && line[first.clone()].split_once('=').is_some_and(|(k, _)| {
                !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            })
        {
            args = rest;
        }
        let Some((first, rest)) = args.split_first() else {
            continue;
        };
        let command = &line[first.clone()];
        if dictionary.ignored(command) || dictionary.aliases.contains(command) {
            continue;
        }
        let tokens = [
            (Some(first), None),
            (
                rest.first().filter(|_| cfg.check_subcommands),
                Some(command),
            ),
        ];
        for (range, parent) in tokens {
            let Some(range) = range else {
                continue;
            };
            if let Some((right, tab)) = dictionary.spelling(&line[range.clone()], parent) {
                let issue = Issue {
                    range: range.clone(),
                    replacement: Some(right.into()),
                    tab: tab && cursor == range.end,
                    subcommand: parent.is_some(),
                    option: false,
                };
                if cursor == range.end {
                    return safe(issue, line);
                }
                found.get_or_insert(issue);
            }
        }
        if cfg.check_options && found.is_none() {
            found = option_issue(line, command, rest);
        }
    }
    found.and_then(|issue| safe(issue, line))
}

fn safe(issue: Issue, line: &str) -> Option<Issue> {
    if let Some((new, _)) = issue.apply(line, line.len())
        && (safety::sensitive(&new) || !safety::risks(&new).is_empty())
    {
        return None;
    }
    Some(issue)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 2] = [
        "git grep echo docker sort trap head ps checkout chmod",
        "customalias",
    ];

    #[test]
    fn checks_commands_in_pipelines_and_subcommands_without_touching_arguments() {
        let cfg = AiSettings::default();
        for (line, wrong, right) in [
            (
                "ps aux | head -1 ps aux | grap -v PID | sort -m -k | head -10",
                "grap",
                "grep",
            ),
            ("echo 'a|b'; gti status", "gti", "git"),
            ("echo 中文 && git chekout main", "chekout", "checkout"),
            ("NAME=value dokcer ps", "dokcer", "docker"),
            ("echo a\\|grap || grpe file", "grpe", "grep"),
        ] {
            let cursor = line.find(wrong).unwrap() + wrong.len();
            let fix = find(line, cursor, NAMES, &cfg).unwrap();
            assert_eq!(&line[fix.range], wrong);
            assert_eq!(fix.replacement.as_deref(), Some(right));
            assert!(fix.tab, "{line}");
            assert!(!find(line, line.len(), NAMES, &cfg).unwrap().tab);
        }
        for line in [
            "echo grap",
            "git sta",
            "git checkout grap",
            "echo 'hi | grap'",
            "echo foo # | grap",
            "./grap",
            "echo $(grap x)",
            "echo a\\|grap",
            "gre",
            "grap --token example",
            " grap",
            "git 'chekout'",
            "customalias",
        ] {
            assert!(find(line, line.len(), NAMES, &cfg).is_none(), "{line}");
        }
    }

    #[test]
    fn preserves_prefixes_aliases_and_session_boundaries() {
        let cfg = AiSettings::default();
        let line = "grap";
        assert!(!find(line, 4, ["graph grep", ""], &cfg).unwrap().tab);
        assert!(find(line, 4, ["grep", "grap"], &cfg).is_none());
        assert!(find(line, 4, ["grap grep", ""], &cfg).is_none());
        assert!(find(line, 4, ["grep", ""], &cfg).unwrap().tab);
        let cfg = AiSettings {
            ignored_commands: "foo, grap".into(),
            ..cfg
        };
        assert!(find(line, 4, NAMES, &cfg).is_none());
    }

    #[test]
    fn incomplete_subcommand_dictionaries_cannot_claim_native_tab() {
        let names = ["docker podman kubectl git npm cargo", ""];
        let cfg = AiSettings::default();
        for line in [
            "docker top",
            "podman top",
            "kubectl set",
            "docker tag",
            "docker stats",
            "kubectl edit",
            "git stage",
            "git check",
            "npm stop",
            "cargo tree",
        ] {
            assert!(find(line, line.len(), names, &cfg).is_none(), "{line}");
        }
        // Short or speculative subcommand matches can be useful hints, but
        // cannot establish that a plug-in or completion has no candidates.
        for line in [
            "docker pul",
            "git pusx",
            "kubectl fet",
            "git statuz",
            "npm starx",
        ] {
            assert!(
                find(line, line.len(), names, &cfg).is_none_or(|issue| !issue.tab),
                "{line}"
            );
        }
        let ext = find("git chekout", 11, ["git git-chekout-extra", ""], &cfg).unwrap();
        assert!(!ext.tab);
    }

    #[test]
    fn options_are_opt_in_and_cannot_take_tab() {
        let line = "docker ps --al";
        let mut cfg = AiSettings::default();
        assert!(find(line, line.len(), NAMES, &cfg).is_none());
        cfg.check_options = true;
        let fix = find(line, line.len(), NAMES, &cfg).unwrap();
        assert_eq!(fix.replacement.as_deref(), Some("--all"));
        assert!(!fix.tab);
        let missing = find("sort -m -k", 10, NAMES, &cfg).unwrap();
        assert_eq!(missing.replacement, None);
        assert!(!missing.tab);
        assert!(find("sort -k 3", 9, NAMES, &cfg).is_none());
    }
}
