//! Syntax colors for the text of a remote file. Grammars come from the bat
//! project through two-face, and syntect applies them.
use super::*;
use egui::text::{LayoutJob, TextFormat};
use std::sync::LazyLock;
use two_face::{
    re_exports::syntect::{
        highlighting::{Color, HighlightIterator, HighlightState, Highlighter, Theme},
        parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet},
    },
    theme::EmbeddedThemeName,
};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

/// Longer lines stay plain. A minified file could block the window for seconds.
const LONGEST: usize = 2000;
/// A large file gets its colors over several frames.
const SLICE: Duration = Duration::from_millis(8);

type State = (ParseState, HighlightState);

struct Line {
    text: String,
    spans: Vec<(egui::Color32, usize)>,
    /// The state after this line. None until the line is parsed.
    state: Option<State>,
}

pub(super) struct Highlight {
    start: State,
    theme: Theme,
    text: String,
    lines: Vec<Line>,
    /// The first line to parse. Everything before it is up to date.
    next: usize,
    /// From this line on, each old state still follows from the one before it.
    settled: usize,
}

fn syntax(path: &Path, text: &str) -> Option<&'static SyntaxReference> {
    let name = path.file_name()?.to_str()?;
    let extension = path.extension().and_then(|e| e.to_str());
    // Names such as Dockerfile are listed as extensions.
    SYNTAXES
        .find_syntax_by_extension(name)
        .or_else(|| SYNTAXES.find_syntax_by_extension(extension?))
        .or_else(|| SYNTAXES.find_syntax_by_first_line(text.lines().next()?))
        .filter(|syntax| syntax.name != "Plain Text")
}

impl Highlight {
    /// None if the type of the file is unknown.
    pub(super) fn new(path: &Path, text: &str, dark: bool) -> Option<Self> {
        let syntax = syntax(path, text)?;
        let name = if dark {
            EmbeddedThemeName::OneHalfDark
        } else {
            EmbeddedThemeName::Github
        };
        let theme = two_face::theme::extra().get(name).clone();
        let colors = HighlightState::new(&Highlighter::new(&theme), ScopeStack::new());
        Some(Self {
            start: (ParseState::new(syntax), colors),
            theme,
            text: String::new(),
            lines: Vec::new(),
            next: 0,
            settled: 0,
        })
    }

    pub(super) fn pending(&self) -> bool {
        self.next < self.lines.len()
    }

    /// Keep the lines before and after an edit.
    fn update(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        let new: Vec<_> = text.split_inclusive('\n').collect();
        let same = |(line, new): &(&Line, &&str)| line.text == **new;
        let head = self.lines.iter().zip(&new).take_while(same).count();
        let tail = self.lines[head..]
            .iter()
            .rev()
            .zip(new[head..].iter().rev())
            .take_while(same)
            .count();
        let (old, end) = (self.lines.len(), new.len() - tail);
        let lines = new[head..end].iter().map(|text| Line {
            text: (*text).to_owned(),
            spans: Vec::new(),
            state: None,
        });
        self.lines.splice(head..old - tail, lines);
        // An earlier edit may still be waiting further down.
        if self.next < old {
            self.settled = self.settled.max(self.next + 1);
        }
        self.settled = end.max((self.settled + new.len()).saturating_sub(old));
        self.next = self.next.min(head);
        self.text = text.to_owned();
    }

    fn parse(&mut self, until: Instant) {
        let highlighter = Highlighter::new(&self.theme);
        while self.next < self.lines.len() {
            let index = self.next;
            let (mut parser, mut colors) = match index.checked_sub(1) {
                Some(last) => self.lines[last].state.clone().expect("parsed line"),
                None => self.start.clone(),
            };
            let line = &mut self.lines[index];
            line.spans.clear();
            if line.text.len() <= LONGEST
                && let Ok(ops) = parser.parse_line(&line.text, &SYNTAXES)
            {
                let parts = HighlightIterator::new(&mut colors, &ops, &line.text, &highlighter);
                for (style, part) in parts {
                    let c = style.foreground;
                    let color = egui::Color32::from_rgb(c.r, c.g, c.b);
                    match line.spans.last_mut() {
                        Some((last, len)) if *last == color => *len += part.len(),
                        _ => line.spans.push((color, part.len())),
                    }
                }
            }
            let state = Some((parser, colors));
            let unchanged = line.state == state;
            line.state = state;
            self.next += 1;
            if unchanged && self.next >= self.settled {
                // The rest was parsed from this very state.
                let rest = self.lines[self.next..].iter();
                self.next += rest.take_while(|line| line.state.is_some()).count();
                self.settled = self.next;
            }
            if Instant::now() >= until {
                break;
            }
        }
    }

    pub(super) fn layout(
        &mut self,
        text: &str,
        font: &egui::FontId,
        ink: egui::Color32,
    ) -> LayoutJob {
        self.update(text);
        self.parse(Instant::now() + SLICE);
        let rgb = |c: Color| egui::Color32::from_rgb(c.r, c.g, c.b);
        let plain = self.theme.settings.foreground.map(rgb);
        let scope = Scope::new("comment").expect("valid scope");
        let comment = Highlighter::new(&self.theme).style_for_stack(&[scope]);
        let comment = rgb(comment.foreground);
        // Ordinary text keeps the color of the window. The comments of these
        // themes are too faint on its background.
        let adjust = |color| match color {
            color if Some(color) == plain => ink,
            color if color == comment => color.lerp_to_gamma(ink, 0.35),
            color => color,
        };
        let mut job = LayoutJob {
            text: text.to_owned(),
            ..Default::default()
        };
        let mut add = |len: usize, color| {
            let start = job.sections.last().map_or(0, |s| s.byte_range.end);
            match job.sections.last_mut() {
                Some(last) if last.format.color == color => last.byte_range.end += len,
                _ => job.sections.push(egui::text::LayoutSection {
                    leading_space: 0.,
                    byte_range: start..start + len,
                    format: TextFormat::simple(font.clone(), color),
                }),
            }
        };
        for line in &self.lines {
            if line.spans.is_empty() {
                add(line.text.len(), ink);
            }
            for (color, len) in &line.spans {
                add(*len, adjust(*color));
            }
        }
        if self.lines.is_empty() {
            add(0, ink);
        }
        job
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: egui::Color32 = egui::Color32::WHITE;

    fn finish(highlight: &mut Highlight, text: &str) -> LayoutJob {
        loop {
            let job = highlight.layout(text, &egui::FontId::monospace(12.), INK);
            if !highlight.pending() {
                return job;
            }
        }
    }

    fn color(job: &LayoutJob, word: &str) -> egui::Color32 {
        let at = job.text.find(word).unwrap();
        let section = job.sections.iter().find(|s| s.byte_range.contains(&at));
        section.unwrap().format.color
    }

    #[test]
    fn file_types_are_recognized_by_name_extension_and_first_line() {
        for (path, first, name) in [
            ("/a/x.py", "", "Python"),
            ("/a/tool", "#!/usr/bin/env python3\n", "Python"),
            ("/a/run", "#!/bin/bash\n", "Bourne Again Shell (bash)"),
            ("/a/Dockerfile", "", "Dockerfile"),
            ("/etc/nginx/nginx.conf", "", "nginx"),
            ("/a/c.toml", "", "TOML"),
            ("/a/c.yml", "", "YAML"),
            ("/a/c.ini", "", "INI"),
        ] {
            assert_eq!(syntax(Path::new(path), first).unwrap().name, name, "{path}");
        }
        for path in ["/a/a.txt", "/a/LICENSE"] {
            assert!(syntax(Path::new(path), "MIT License").is_none());
        }
    }

    #[test]
    fn keywords_and_fenced_code_have_their_own_colors() {
        for dark in [true, false] {
            let python = "def main():\n    return 'text'  # note\n";
            let mut highlight = Highlight::new(Path::new("a.py"), python, dark).unwrap();
            let job = finish(&mut highlight, python);
            let [def, string, comment] = ["def", "text", "note"].map(|word| color(&job, word));
            assert!(def != INK && string != INK && comment != INK);
            assert!(def != string && string != comment);
            let markdown = format!("plain words\n\n```python\n{python}```\n");
            let mut highlight = Highlight::new(Path::new("a.md"), &markdown, dark).unwrap();
            let job = finish(&mut highlight, &markdown);
            assert_eq!(color(&job, "def"), def);
            assert_eq!(color(&job, "plain"), INK);
        }
    }

    #[test]
    fn edits_give_the_same_colors_as_a_new_parse() {
        let source = "a = 1\ndef f():\n    return a\n".repeat(20);
        let line = source.len() / 2;
        let at = line + source[line..].find("def").unwrap();
        // Opening a string changes every line after it, closing it restores them.
        let opened = format!("{}\"\"\"\n{}", &source[..at], &source[at..]);
        let steps = [
            source.clone(),
            opened.clone(),
            format!("x{opened}"),
            source[at..].to_owned(),
            String::new(),
            format!("{source}é = 'ü'"),
            source,
        ];
        let path = Path::new("a.py");
        for rushed in [false, true] {
            let mut edited = Highlight::new(path, "", true).unwrap();
            for text in &steps {
                if rushed {
                    // The next edit arrives before the colors are complete.
                    edited.update(text);
                    for _ in 0..40 {
                        edited.parse(Instant::now());
                    }
                    if text != steps.last().unwrap() {
                        continue;
                    }
                }
                let job = finish(&mut edited, text);
                let fresh = finish(&mut Highlight::new(path, "", true).unwrap(), text);
                assert_eq!(job.sections, fresh.sections);
            }
        }
    }
}
