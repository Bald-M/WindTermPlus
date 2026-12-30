//! Grey code after the cursor of the file editor.
use super::*;
use crate::ai::{Job, blocking, code, provider::connect};
use egui::{Galley, text::CCursor, text_edit::TextEditOutput};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Completion {
    /// The cursor in characters and the size of the text, when last seen.
    at: usize,
    len: usize,
    /// The time of an edit that no request has covered yet.
    changed: Option<Instant>,
    job: Option<Job<Option<String>>>,
    ghost: Option<String>,
    /// The suggestion has just arrived.
    fresh: bool,
    paused: Option<Instant>,
    pub error: Option<UiError>,
}

/// The byte position of a character.
pub(super) fn byte(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
}

/// A suggestion laid out after the cursor, wrapped like the text of the editor.
fn layout(
    ctx: &Context,
    galley: &Galley,
    at: usize,
    ghost: &str,
    font: &egui::FontId,
) -> Arc<Galley> {
    let cursor = galley.pos_from_cursor(CCursor::new(at));
    let format = egui::TextFormat::simple(font.clone(), egui::Color32::PLACEHOLDER);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = galley.job.wrap.max_width;
    job.first_row_min_height = cursor.height();
    job.append(ghost, cursor.left(), format);
    ctx.fonts_mut(|f| f.layout_job(job))
}

/// Rows moved down to make room for a suggestion with several rows.
pub(super) struct Room {
    at: usize,
    len: usize,
    ghost: String,
}

impl Room {
    pub fn open(&self, ctx: &Context, galley: Arc<Galley>, font: &egui::FontId) -> Arc<Galley> {
        // The text may have changed since the suggestion was made.
        if galley.text().len() != self.len {
            return galley;
        }
        let row = galley.layout_from_cursor(CCursor::new(self.at)).row;
        let ghost = layout(ctx, &galley, self.at, &self.ghost, font);
        let space = ghost.size().y - galley.rows[row].rect().height();
        if space <= 0. {
            return galley;
        }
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
            ghost: self.ghost()?.into(),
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
                self.fresh = ghost.is_some();
                self.ghost = ghost;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e);
                self.paused = Some(Instant::now() + suggestion::RETRY);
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

    pub fn paint(&mut self, ui: &Ui, p: Palette, output: &TextEditOutput, font: &egui::FontId) {
        let Some(ghost) = self.ghost() else { return };
        let galley = layout(ui.ctx(), &output.galley, self.at, ghost, font);
        let cursor = output.galley.pos_from_cursor(CCursor::new(self.at));
        let cursor = cursor.translate(output.galley_pos.to_vec2());
        let at = egui::pos2(output.galley_pos.x, cursor.top());
        let area = Rect::from_min_size(at, galley.size());
        let ink = p.text.gamma_multiply(0.45);
        ui.painter().galley(at, galley, ink);
        // Show all of it, unless the user has scrolled away.
        if std::mem::take(&mut self.fresh) && ui.clip_rect().intersects(cursor) {
            ui.scroll_to_rect(area, None);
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
            let old = ctx.fonts_mut(|f| f.layout(text, font.clone(), egui::Color32::WHITE, 200.));
            let room = |at, len, ghost: &str| {
                let ghost = ghost.into();
                Room { at, len, ghost }.open(ctx, old.clone(), &font)
            };
            let new = room(3, 5, "x\ny\nz");
            let height = old.rows[1].rect().height();
            assert_eq!(new.rows[1].pos, old.rows[1].pos);
            assert_eq!(new.rows[2].pos.y, old.rows[2].pos.y + 2. * height);
            assert_eq!(new.size().y, old.size().y + 2. * height);
            assert_eq!(room(3, 5, "x").size(), old.size());
            assert_eq!(room(3, 4, "x\ny").size(), old.size());
            // A long line takes several rows, also when none of it fits after the cursor.
            for ghost in ["wide ".repeat(60), "w".repeat(290)] {
                let ghost = layout(ctx, &old, 3, &ghost, &font);
                assert!(ghost.rows.len() > 1 && ghost.size().x <= 200.);
                assert!((ghost.size().y / height).fract() < 0.01);
            }
        });
    }
}
