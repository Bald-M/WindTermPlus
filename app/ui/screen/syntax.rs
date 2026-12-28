//! Colors for the words of a shell, as the original's lexers assign them.
use eframe::egui::Color32;
use regex::Regex;
use std::sync::LazyLock;

use super::super::theme::hex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Sign,
    Command,
    Option,
    Operator,
    Pair(u8),
    Unpaired,
    String,
    Escape,
    Placeholder,
    Invalid,
    Heading,
    Address,
    Link,
    Path,
    Number,
    Assign,
    Good,
    Info,
    Warn,
    Bad,
    Debug,
}

impl Ink {
    pub fn color(self, dark: bool) -> Color32 {
        let (on_dark, on_light) = match self {
            Self::Sign => (0xf92672, 0x4b69c6),
            Self::Command => (0x66d9ef, 0x1e90ff),
            Self::Option => (0xfd971f, 0xfd971f),
            Self::Operator => (0xa6e22e, 0x3cb371),
            Self::Pair(0) => (0xa6e22e, 0x1e90ff),
            Self::Pair(1) => (0xda70d6, 0xda70d6),
            Self::Pair(_) => (0x1e90ff, 0xffa500),
            Self::Unpaired => (0xff0000, 0xff0000),
            Self::String => (0xe6db74, 0x448c27),
            Self::Escape => (0xae81ff, 0x777777),
            Self::Placeholder => (0xae81ff, 0x9c5d27),
            Self::Invalid => (0xf92672, 0x660000),
            Self::Heading | Self::Address => (0xa6e22e, 0x20b2aa),
            Self::Link => (0x66d9ef, 0x66d9ef),
            Self::Path => (0xe6db74, 0xff8c00),
            Self::Number => (0xae81ff, 0xdda0dd),
            Self::Assign => (0x75715e, 0x75715e),
            Self::Good => (0x32cd32, 0x32cd32),
            Self::Info => (0x6796e6, 0x6796e6),
            Self::Warn => (0xcd9731, 0xcd9731),
            Self::Bad => (0xf44747, 0xf44747),
            Self::Debug => (0xb267e6, 0xb267e6),
        };
        hex(if dark { on_dark } else { on_light })
    }

    pub fn underline(self, dark: bool) -> Option<Color32> {
        match self {
            Self::Link | Self::Address => Some(hex(if dark { 0x666666 } else { 0x333333 })),
            _ => None,
        }
    }
}

/// What must hold around a match. The regex crate has no lookaround.
#[derive(Clone, Copy, PartialEq)]
enum Around {
    Any,
    /// Follows a blank and ends in a word.
    Word,
    /// Follows a blank.
    Blank,
    /// Follows `[` or `|`.
    Choice,
    /// Follows a prompt sign or a pipe.
    Lead,
    /// Stands alone, outside names and versions.
    Alone,
}

struct Rule {
    regex: Regex,
    /// The style of the first group, then of the groups inside it.
    inks: &'static [Ink],
    around: Around,
    prompt: bool,
    output: bool,
}

impl Rule {
    fn fits(&self, line: &str, start: usize, end: usize) -> bool {
        let before = line[..start].chars().next_back();
        let blank = before.is_none_or(char::is_whitespace);
        let word = line[..end].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
        match self.around {
            Around::Any => true,
            Around::Word => blank && word,
            Around::Blank => blank,
            Around::Choice => matches!(before, Some('[' | '|')) && word,
            Around::Lead => {
                let sign = line[..start].trim_end_matches([' ', '\t']);
                sign.ends_with(['|', '#', '%', '$'])
            }
            Around::Alone => {
                let mut left = line[..start].chars().rev();
                let hyphen =
                    left.next() == Some('-') && left.next().is_some_and(|c| !c.is_whitespace());
                !hyphen
                    && !before.is_some_and(|c| c.is_ascii_alphanumeric() || "_.".contains(c))
                    && !line[end..]
                        .starts_with(|c: char| c.is_ascii_alphanumeric() || "_-".contains(c))
            }
        }
    }
}

// In the order that decides between two matches at the same place.
static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    use Around::*;
    use Ink::*;
    let rule = |regex: &str, inks, around, prompt, output| Rule {
        regex: Regex::new(regex).unwrap(),
        inks,
        around,
        prompt,
        output,
    };
    let octet = r"(?:25[0-5]|2[0-4]\d|[01]?\d\d?)";
    let mut v6 = vec![r"::(?:H:){0,6}H".to_owned()];
    v6.extend((1..7).map(|n| format!("(?:H:){{1,{n}}}(?::H){{1,{}}}", 7 - n)));
    v6.push("(?:H:){7}H".into());
    v6.push("(?:H:){1,7}:".into());
    let ip = format!(
        r"(?i)\b((?:{octet}\.){{3}}{octet}|{})\b",
        v6.join("|").replace('H', "[a-f0-9]{1,4}")
    );
    vec![
        rule(
            r#"\b((?:https?|ftps?|sftp|ssh|telnet|file)://[^\s"'<>]+)"#,
            &[Link],
            Any,
            true,
            true,
        ),
        rule(r"([\w.-]+)(?:\s|$)", &[Command], Lead, true, false),
        rule(
            r"(?i)\b(bad|cannot(?: \w+)?|denied|deprecated|disabled|errors?|fail(?:ed)?|failure|false|important|incorrect|invalid|no(?: \w+)?|none|(?:(?:do|does|can|will|could|should|would) )?not(?: \w+)?|(?:do|does|ca|wo|could|should|would)n't(?:(?: be)? \w+)?|refused|unknown|unsupported|warn(?:ing)?|wrong)\b",
            &[Bad],
            Any,
            false,
            true,
        ),
        rule(
            r"(?i)\b(can(?: \w+)?|correct(?:ly)?|known|ok|pass(?:ed)?|success(?:ful(?:ly)?)?|supported|true|yes|valid)\b",
            &[Good],
            Any,
            false,
            true,
        ),
        rule(
            r"(?i)\b(closed|exited|debug|disconnected|skipped|stopped|sudo|terminated)\b",
            &[Warn],
            Any,
            false,
            true,
        ),
        rule(
            r"(?i)\b(access|any|authentication|connection|disconnection|info|login|operation|password|permission)\b",
            &[Info],
            Any,
            false,
            true,
        ),
        // The mode column of `ls -l`. Its letters are styled one by one.
        rule(
            r"([bcCdDlMnpPs?-](?:[rw-]{2}[xsStT-]){3}[+.]?) ",
            &[Debug],
            Blank,
            false,
            true,
        ),
        rule(r"(--?\w[-\w]*)", &[Option], Choice, true, true),
        rule(
            r"(--?\w[-\w]*(?:(=)(\w+))?)",
            &[Option, Assign, Info],
            Word,
            true,
            true,
        ),
        rule(r"([=:;|?*$<>&+-])", &[Operator], Any, true, true),
        rule(r"([()\[\]{}])", &[Pair(0)], Any, true, true),
        rule(r#"(["'])"#, &[String], Any, true, true),
        rule(&ip, &[Address], Any, true, true),
        rule(
            r"([!-.0-~]*/[!-.0-~]+(?:/[!-.0-~]+)*/?|[!-.0-~]+/)",
            &[Path],
            Any,
            true,
            false,
        ),
        rule(
            r"(?i)\b((?:[a-f0-9]{2}:){5}[a-f0-9]{2}|(?:[a-f0-9]{2}-){5}[a-f0-9]{2})\b",
            &[Heading],
            Any,
            false,
            true,
        ),
        rule(
            r"\b(\d{4}[/-]\d{1,2}[/-]\d{1,2}(?:[ T]\d{1,2}(?::\d{2}){1,2}(?:\.\d+)?Z?(?: (GMT))?)?)\b",
            &[Heading, Warn],
            Any,
            false,
            true,
        ),
        rule(
            r"\b(\d{1,2}[/-]\d{1,2}[/-]\d{2}(?:\d{2})?|\d{8}T\d{6}Z?)\b",
            &[Heading],
            Any,
            false,
            true,
        ),
        rule(
            r"\b(\d{1,2}(?::\d{2}){1,2}(?:\.\d+)?(?: (?:(AM|GMT)|(PM)))?)\b",
            &[Heading, Warn, Info],
            Any,
            false,
            true,
        ),
        rule(
            r"(?i)\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sept?|Oct|Nov|Dec|Mon|Tues?|Wed|Thur?|Fri|Sat|Sun)\b",
            &[Heading],
            Any,
            false,
            true,
        ),
        rule(
            r"(0x[[:xdigit:]]+|(?:[[:xdigit:]]{4}){1,2})\b",
            &[Number],
            Blank,
            true,
            true,
        ),
        rule(
            r"(\d+(?:\.\d+)*(?:e[+-]\d+)?%?)",
            &[Number],
            Around::Alone,
            true,
            true,
        ),
    ]
});

static ESCAPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"\\(?:(\\|[abefnprtv'"?]|[0-3]\d{0,2}|[4-7]\d?|x[a-fA-F0-9]{0,2}|u[a-fA-F0-9]{0,4}|U[a-fA-F0-9]{0,8})|.)|%(?:((?:\d+\$)?[#0\- +']*[,;:_]?(?:-?\d+|\*(?:-?\d+\$)?)?(?:\.(?:-?\d+|\*(?:-?\d+\$)?)?)?(?:hh|h|ll|l|j|t|z|q|L|vh|vl|v|hv|hl)?[diouxXDOUeEfFgGaACcSspn%]))?"#).unwrap()
});

/// The style of each character of a line. `sign` is the place of its prompt sign.
pub(super) fn styles(line: &[char], sign: Option<usize>) -> Vec<Option<Ink>> {
    // One byte for each character. Other scripts take no part in any rule.
    let text: String = line
        .iter()
        .map(|c| if c.is_ascii() { *c } else { '\u{1}' })
        .collect();
    let mut out = vec![None; text.len()];
    let mut at = 0;
    if let Some(sign) = sign {
        out[sign] = Some(Ink::Sign);
        at = sign + 1;
    }
    let rules: Vec<_> = RULES
        .iter()
        .filter(|r| if sign.is_some() { r.prompt } else { r.output })
        .collect();
    let mut found: Vec<Option<regex::Captures>> = Vec::new();
    let mut open = Vec::new();
    let seek = |rule: &Rule, mut from: usize| {
        while let Some(found) = rule.regex.captures_at(&text, from) {
            let hit = found.get(1).unwrap();
            if rule.fits(&text, hit.start(), hit.end()) {
                return Some(found);
            }
            // A place inside a rejected word or number is rejected as well.
            // Step over it, or a long one takes quadratic time.
            from = match rule.around {
                Around::Word | Around::Choice | Around::Lead => hit.end(),
                Around::Alone => {
                    let digits = |b: &u8| b.is_ascii_digit() || *b == b'.';
                    hit.start() + hit.as_str().bytes().take_while(|b| digits(b)).count()
                }
                Around::Any | Around::Blank => hit.start() + 1,
            };
        }
        None
    };
    found.extend(rules.iter().map(|rule| seek(rule, at)));
    loop {
        for (rule, found) in rules.iter().zip(&mut found) {
            if found
                .as_ref()
                .is_some_and(|f| f.get(1).unwrap().start() < at)
            {
                *found = seek(rule, at);
            }
        }
        let Some((index, hit)) = found
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((i, f.as_ref()?.get(1)?)))
            .min_by_key(|(i, hit)| (hit.start(), *i))
        else {
            break;
        };
        let range = hit.range();
        at = range.end;
        let inks = rules[index].inks;
        match inks[0] {
            Ink::String => {
                let quote = hit.as_str();
                let end = text[at..].find(quote).map_or(text.len(), |n| at + n + 1);
                out[range.start..end].fill(Some(Ink::String));
                for part in ESCAPE.captures_iter(&text[at..end]) {
                    let ink = if part.get(1).is_some() {
                        Ink::Escape
                    } else if part.get(2).is_some() {
                        Ink::Placeholder
                    } else {
                        Ink::Invalid
                    };
                    let part = part.get(0).unwrap().range();
                    out[at + part.start..at + part.end].fill(Some(ink));
                }
                at = end;
            }
            Ink::Pair(_) => {
                let c = hit.as_str();
                out[range.start] = Some(if let Some(n) = "([{".find(c) {
                    let level = (open.len() % 3) as u8;
                    open.push((n, level));
                    Ink::Pair(level)
                } else if open.last().map(|(n, _)| *n) == ")]}".find(c) {
                    Ink::Pair(open.pop().unwrap().1)
                } else {
                    Ink::Unpaired
                });
            }
            Ink::Debug => {
                for i in range {
                    out[i] = match line[i] {
                        'b' | 'c' | 'd' | 'l' | 'p' => Some(Ink::Debug),
                        'r' => Some(Ink::Info),
                        'w' => Some(Ink::Warn),
                        'x' | 's' | 'S' | 't' | 'T' => Some(Ink::Bad),
                        _ => None,
                    };
                }
            }
            ink => {
                out[range].fill(Some(ink));
                let groups = found[index].as_ref().unwrap();
                for (n, ink) in inks.iter().enumerate().skip(1) {
                    if let Some(part) = groups.get(n + 1) {
                        out[part.range()].fill(Some(*ink));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(line: &str, sign: Option<usize>) -> Vec<(String, Ink)> {
        let line: Vec<char> = line.chars().collect();
        let inks = styles(&line, sign);
        assert_eq!(inks.len(), line.len());
        let mut out: Vec<(String, Ink)> = Vec::new();
        let mut last = None;
        for (c, ink) in line.iter().zip(inks) {
            if let Some(ink) = ink {
                if last == Some(ink) {
                    out.last_mut().unwrap().0.push(*c);
                } else {
                    out.push((c.to_string(), ink));
                }
            }
            last = ink;
        }
        out
    }

    #[test]
    fn a_prompt_line_marks_the_command_its_options_and_paths() {
        let found = parts("test $ ls -la --sort=size /usr/bin | head -5", Some(5));
        let expected = [
            ("$", Ink::Sign),
            ("ls", Ink::Command),
            ("-la", Ink::Option),
            ("--sort", Ink::Option),
            ("=", Ink::Assign),
            ("size", Ink::Info),
            ("/usr/bin", Ink::Path),
            ("|", Ink::Operator),
            ("head", Ink::Command),
            ("-5", Ink::Option),
        ];
        assert_eq!(found, expected.map(|(s, ink)| (s.to_owned(), ink)));
    }

    #[test]
    fn output_marks_values_and_outcomes_but_no_commands() {
        let line = r#"你好 256 http://a.b/c 127.0.0.1 "s\n%d" 12:30:01 ok not found a1 /usr"#;
        let expected = [
            ("256", Ink::Number),
            ("http://a.b/c", Ink::Link),
            ("127.0.0.1", Ink::Address),
            ("\"s", Ink::String),
            ("\\n", Ink::Escape),
            ("%d", Ink::Placeholder),
            ("\"", Ink::String),
            ("12:30:01", Ink::Heading),
            ("ok", Ink::Good),
            ("not found", Ink::Bad),
        ];
        assert_eq!(
            parts(line, None),
            expected.map(|(s, ink)| (s.to_owned(), ink))
        );
        assert_eq!(
            parts("([)", None).iter().map(|v| v.1).collect::<Vec<_>>(),
            [Ink::Pair(0), Ink::Pair(1), Ink::Unpaired]
        );
        assert_eq!(parts("drwx------ 2", None)[0], ("d".into(), Ink::Debug));
        assert!(
            parts("v1.2 a-3 \"", None)
                .iter()
                .all(|v| v.1 != Ink::Number)
        );
        assert!(styles(&[], None).is_empty());
    }
}
