//! A correction belongs to exactly one visible echo. The shell remains the
//! owner of the buffer and checks the echo again when it receives an edit.
use super::*;
use crate::{
    ai::{
        Job, blocking,
        context::{self, Shared, Step},
        correction::{self, Issue},
        history,
        provider::connect,
    },
    session::{Console, Input},
};

pub(super) struct Correction {
    serial: u64,
    inputs: u64,
    pub source: Input,
    changed: Instant,
    checked: bool,
    pub issue: Option<Issue>,
    pub underline: bool,
    pub review: Review,
    pub preview: bool,
    pub visible: bool,
    pub tab_visible: bool,
}

pub(super) enum Accept {
    Tab,
    Click,
    Preview,
}

pub(super) enum Review {
    Idle,
    Loading(Job<Option<Step>>),
    Ready(Step),
    Failed(String),
    Done,
}

impl Correction {
    fn current(&self, session: &Session) -> bool {
        if self.serial != session.serial
            || self.inputs != session.inputs.get()
            || session.grid.lock().grid().display_offset() != 0
        {
            return false;
        }
        matches!(session.console(), Console::Line(input) if input == self.source)
    }

    pub fn dismiss(&mut self) {
        self.checked = true;
        self.issue = None;
        self.review = Review::Done;
        self.preview = false;
        self.visible = false;
        self.tab_visible = false;
    }

    pub fn apply(&mut self, session: &Session, accept: Accept) -> bool {
        if !self.current(session) {
            return false;
        }
        let Some(point) = self.source.edit_cursor else {
            return false;
        };
        let change = if matches!(accept, Accept::Preview) {
            match &self.review {
                Review::Ready(step) if self.preview => {
                    Some((step.command.clone(), step.command.len()))
                }
                _ => None,
            }
        } else {
            self.issue
                .as_ref()
                .and_then(|i| i.apply(&self.source.text, point))
        };
        let sent = change.is_some_and(|(new, cursor)| {
            session.replace_input(&self.source, &new, cursor, matches!(accept, Accept::Tab))
        });
        self.dismiss();
        sent
    }
}

impl TerminalApp {
    pub(super) fn check_line(&mut self, ctx: &Context) {
        let cfg = &self.cfg.ai;
        let focused = self.last_focus.and_then(|id| {
            let pane = self.desk.panes.get(&id)?;
            let session = pane.session.as_ref().ok()?;
            if !cfg.enabled
                || (!cfg.spell_check && !cfg.semantic_check)
                || self.cfg.private_commands
                || !self.preedit.is_empty()
                || matches!(pane.target, Target::Remote(Protocol::Sftp, _))
                || session.grid.lock().grid().display_offset() != 0
            {
                return None;
            }
            let Console::Line(input) = session.console() else {
                return None;
            };
            (input.confirmed
                && (input.at_end || input.edit_cursor.is_some())
                && self
                    .suggestions
                    .allows_correction(ctx, session.serial, &input.text)
                && input.text.len() >= 3)
                .then_some((id, session, input))
        });
        let Some((id, session, source)) = focused else {
            self.correction = None;
            return;
        };
        let now = Instant::now();
        let serial = session.serial;
        let inputs = session.inputs.get();
        if !self
            .correction
            .as_ref()
            .is_some_and(|c| c.serial == serial && c.inputs == inputs && c.source == source)
        {
            if !history::keep(&source.text) {
                self.correction = None;
                return;
            }
            self.correction = Some(Correction {
                serial,
                inputs,
                source,
                changed: now,
                checked: false,
                issue: None,
                underline: cfg.underline_errors,
                review: Review::Idle,
                preview: false,
                visible: false,
                tab_visible: false,
            });
        }
        let check = self.correction.as_mut().unwrap();
        check.visible = false;
        check.tab_visible = false;
        let elapsed = now.duration_since(check.changed);
        if !check.checked {
            let wait = Duration::from_millis(cfg.correction_delay.into()).saturating_sub(elapsed);
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
                return;
            }
            check.checked = true;
            let (commands, locals) = session.command_names();
            check.issue = correction::find(
                &check.source.text,
                check.source.edit_cursor.unwrap_or(usize::MAX),
                [&commands, &locals],
                cfg,
            );
        }
        if let Review::Loading(job) = &check.review
            && let Some(result) = job.poll()
        {
            check.review = match result {
                Ok(Some(step)) => Review::Ready(step),
                Ok(None) => Review::Done,
                Err(e) => Review::Failed(e.text(self.cfg.language)),
            };
        }
        if !matches!(check.review, Review::Idle)
            || !cfg.semantic_check
            || !check.source.at_end
            || check.source.edit_cursor.is_none()
            || !cfg.configured()
        {
            return;
        }
        let wait = Duration::from_millis(cfg.delay.into()).saturating_sub(elapsed);
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        let Ok(endpoint) = cfg.endpoint() else {
            return;
        };
        let line = check.source.text.clone();
        let facts = self.facts(id);
        let vault = self.assistant.vault.clone();
        let lang = self.cfg.language;
        self.correction.as_mut().unwrap().review = Review::Loading(Job::start(ctx, async move {
            // A redacted command cannot be faithfully round-tripped. Skip it.
            let shared = Shared {
                current_input: line.clone(),
                ..Default::default()
            };
            let (mut env, _) = facts.resolve(Some(shared), false).await;
            if env.shared.take().is_none_or(|s| s.current_input != line) {
                return Ok(None);
            }
            let base = endpoint.base.clone();
            let key = blocking(move || vault.get(&base)).await?;
            context::review(connect(endpoint, key)?, lang, env, line).await
        }));
    }

    pub(super) fn correction_key(&mut self, key: Key, modifiers: egui::Modifiers) -> bool {
        if !modifiers.is_none()
            || !matches!(key, Key::Tab | Key::Escape)
            || !self.cfg.ai.enabled
            || self.cfg.private_commands
            || self.last_focus != self.desk.active_id()
        {
            return false;
        }
        let Some(session) = self
            .desk
            .active()
            .and_then(|pane| pane.session.as_ref().ok())
        else {
            return false;
        };
        let Some(check) = &mut self.correction else {
            return false;
        };
        if !check.visible
            || !check.current(session)
            || self.suggestions.ghost(session.serial).is_some()
        {
            return false;
        }
        if key == Key::Escape {
            check.dismiss();
            true
        } else {
            check.tab_visible
                && self.cfg.ai.spell_check
                && self.cfg.ai.correction_tab
                && check.apply(session, Accept::Tab)
        }
    }
}
