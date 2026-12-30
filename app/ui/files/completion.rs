//! Grey code after the cursor of the file editor.
use super::*;
use crate::ai::{Job, blocking, code, provider::connect};
use egui::{Galley, text::CCursor, text_edit::TextEditOutput};
use std::sync::Arc;

/// After a failure, typing does not contact the service for a while.
const RETRY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(super) struct Completion {
    /// The cursor in characters and the size of the text, when last seen.
    at: usize,
    len: usize,
    /// The time of an edit that no request has covered yet.
    changed: Option<Instant>,
    job: Option<Job<Option<String>>>,
    ghost: Option<String>,
    paused: Option<Instant>,
    pub error: Option<UiError>,
}

/// The byte position of a character.
pub(super) fn byte(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
}

/// Rows moved down to make room for a suggestion with several lines.
#[derive(Clone, Copy)]
pub(super) struct Room {
    at: usize,
    len: usize,
    lines: usize,
}

impl Room {
    pub fn open(self, galley: Arc<Galley>) -> Arc<Galley> {
        // The text may have changed since the suggestion was made.
        if self.lines == 0 || galley.text().len() != self.len {
            return galley;
        }
        let row = galley.layout_from_cursor(CCursor::new(self.at)).row;
        let space = self.lines as f32 * galley.rows[row].rect().height();
        let mut galley = Arc::unwrap_or_clone(galley);
        for row in &mut galley.rows[row + 1..] {
            row.pos.y += space;
        }
        galley.rect.max.y += space;
        galley.mesh_bounds.max.y += space;
        Arc::new(galley)
    }
}

impl Completion {
    pub fn cancel(&mut self) {
        self.changed = None;
        self.job = None;
        self.ghost = None;
    }

    pub fn ghost(&self) -> Option<&str> {
        self.ghost.as_deref()
    }

    pub fn room(&self) -> Option<Room> {
        Some(Room {
            at: self.at,
            len: self.len,
            lines: self.ghost()?.matches('\n').count(),
        })
    }

    /// The suggestion and its position, if it is still the current one.
    pub fn accept(&mut self, content: &str) -> Option<(usize, String)> {
        if content.len() != self.len {
            return None;
        }
        Some((byte(content, self.at), self.ghost.take()?))
    }

    /// Follow the editor. A suggestion stays while the user types its text.
    pub fn observe(
        &mut self,
        content: &str,
        cursor: Option<egui::text::CCursorRange>,
        changed: bool,
        now: Instant,
    ) {
        let Some(cursor) = cursor else {
            return self.cancel();
        };
        let at = cursor.primary.index;
        if changed {
            self.job = None;
            let ghost = self.ghost.take();
            self.ghost = ghost.and_then(|ghost| {
                let typed = content.get(byte(content, self.at)..byte(content, at))?;
                let rest = ghost.strip_prefix(typed)?;
                (content.len() == self.len + typed.len() && !rest.is_empty()).then(|| rest.into())
            });
            self.changed = self.ghost.is_none().then_some(now);
        } else if at != self.at || !cursor.is_empty() {
            self.cancel();
        }
        self.at = at;
        self.len = content.len();
    }

    pub fn poll(&mut self) {
        let Some(result) = self.job.as_ref().and_then(Job::poll) else {
            return;
        };
        self.job = None;
        match result {
            Ok(ghost) => {
                self.ghost = ghost;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e);
                self.paused = Some(Instant::now() + RETRY);
            }
        }
    }

    /// Ask for a suggestion once the typing pauses at the end of a line.
    pub fn request(&mut self, ctx: &Context, app: &TerminalApp, path: &Path, content: &str) {
        let Some(changed) = self.changed else { return };
        let cfg = &app.cfg.ai;
        let wait = Duration::from_millis(cfg.delay.into()).saturating_sub(changed.elapsed());
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        self.changed = None;
        let at = byte(content, self.at);
        let rest = content[at..].split('\n').next().unwrap_or_default();
        if self.paused.is_some_and(|until| Instant::now() < until)
            || content.trim().is_empty()
            || !rest.trim().is_empty()
        {
            return;
        }
        let Ok(endpoint) = cfg.endpoint() else { return };
        let vault = app.assistant.vault.clone();
        let (path, content) = (path.to_owned(), content.to_owned());
        self.job = Some(Job::start(ctx, async move {
            // A line with a credential is no failure. There is just no suggestion.
            let excerpt = blocking(move || Ok(code::Excerpt::new(&path, &content, at..at).ok()));
            let Some(excerpt) = excerpt.await? else {
                return Ok(None);
            };
            let base = endpoint.base.clone();
            let key = blocking(move || vault.get(&base)).await?;
            code::complete(connect(endpoint, key)?, excerpt).await
        }));
    }

    pub fn paint(&self, ui: &Ui, p: Palette, output: &TextEditOutput, font: &egui::FontId) {
        let Some(ghost) = self.ghost() else { return };
        let cursor = output.galley.pos_from_cursor(CCursor::new(self.at));
        let origin = output.galley_pos.to_vec2();
        let painter = ui.painter_at(ui.clip_rect().intersect(output.response.rect));
        for (i, line) in ghost.split('\n').enumerate() {
            let x = if i == 0 { cursor.left() } else { 0. };
            let at = egui::pos2(x, cursor.top() + i as f32 * cursor.height()) + origin;
            let ink = p.text.gamma_multiply(0.45);
            // Lay out like the editor, which draws a tab as four spaces.
            let galley = painter.layout_no_wrap(line.to_owned(), font.clone(), ink);
            painter.galley(at, galley, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::text::CCursorRange;

    fn at(index: usize) -> Option<CCursorRange> {
        Some(CCursorRange::one(CCursor::new(index)))
    }

    #[test]
    fn a_suggestion_shrinks_while_its_text_is_typed_and_ends_with_any_other_edit() {
        let now = Instant::now();
        let start = || {
            let mut c = Completion::default();
            c.observe("é = r", at(5), true, now);
            assert!(c.changed.is_some());
            c.ghost = Some("un()\nx".into());
            c
        };
        let mut c = start();
        c.observe("é = ru", at(6), true, now);
        assert_eq!(c.ghost(), Some("n()\nx"));
        assert_eq!(c.accept("é = ru"), Some((7, "n()\nx".into())));
        for (text, cursor, changed) in [
            ("é = rx", at(6), true),
            ("é = ", at(4), true),
            ("é = r", at(4), false),
            ("é = r", None, false),
            // The same letter somewhere else.
            ("ué = r", at(1), true),
        ] {
            let mut c = start();
            c.observe(text, cursor, changed, now);
            assert_eq!(c.ghost(), None, "{text}");
        }
        let mut c = start();
        c.observe("é = run()\nx", at(11), true, now);
        assert_eq!(c.ghost(), None);
        assert!(start().accept("other").is_none());
    }

    #[test]
    fn rows_below_a_suggestion_move_down() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let font = egui::FontId::monospace(12.);
            let text = "a\nb\nc".to_owned();
            let old = ctx.fonts_mut(|f| f.layout_no_wrap(text, font, egui::Color32::WHITE));
            let room = |len| Room {
                at: 3,
                len,
                lines: 2,
            };
            let new = room(5).open(old.clone());
            let height = old.rows[1].rect().height();
            assert_eq!(new.rows[1].pos, old.rows[1].pos);
            assert_eq!(new.rows[2].pos.y, old.rows[2].pos.y + 2. * height);
            assert_eq!(new.size().y, old.size().y + 2. * height);
            assert_eq!(room(4).open(old.clone()).size(), old.size());
        });
    }
}
