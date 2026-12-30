//! Inline suggestions after the cursor of the focused terminal.
use super::*;
use crate::{
    ai::{
        Job, blocking,
        context::{self, Shared},
        history,
        prediction::{Edit, Predictor, SETTLE},
        provider::connect,
        removed::Removed,
        safety,
    },
    session::Console,
};
use command_bar::Scope;
use std::collections::{BTreeMap, VecDeque};

const MAX_COMMANDS: usize = 500;
pub(super) const RETRY: Duration = Duration::from_secs(30);
/// Screen rows of output searched for a name.
const OUTPUT_ROWS: u16 = 200;

enum File {
    Loading(Job<Vec<String>>),
    Ready(Vec<String>),
}

#[derive(Default)]
pub(super) struct Suggestions {
    /// By session serial, so a reconnected pane starts from nothing.
    predictors: BTreeMap<u64, Predictor>,
    /// Commands submitted in this window, kept in memory for new sessions to the
    /// same target only.
    commands: Vec<(Scope, VecDeque<String>)>,
    pub home: Option<PathBuf>,
    files: BTreeMap<String, File>,
    paused: Option<Instant>,
}

impl Suggestions {
    pub fn reset(&mut self) {
        self.predictors.values_mut().for_each(Predictor::reset);
        self.files.clear();
        self.paused = None;
    }

    pub fn allows_correction(&self, ctx: &Context, serial: u64, text: &str) -> bool {
        let Some(predictor) = self.predictors.get(&serial) else {
            return false;
        };
        // Moving into a line drops the prediction. Keep the echo timer alive
        // even when the cursor does not blink and there is no further output.
        if !predictor.settled(text, Instant::now()) {
            ctx.request_repaint_after(SETTLE);
            return false;
        }
        predictor.allows_correction()
    }

    pub fn ghost(&self, serial: u64) -> Option<screen::Ghost<'_>> {
        let predictor = self.predictors.get(&serial)?;
        Some(screen::Ghost {
            text: predictor.suffix()?,
            position: predictor.position(),
        })
    }

    pub fn recent(&self, serial: u64) -> impl Iterator<Item = &String> {
        self.predictors
            .get(&serial)
            .into_iter()
            .flat_map(|p| &p.recent)
    }

    pub fn record(&mut self, serial: u64, target: &Target, command: &str) {
        if !history::keep(command) {
            return;
        }
        self.predictors.entry(serial).or_default().record(command);
        let scope = Scope::from(target);
        let index = self.commands.iter().position(|(s, _)| *s == scope);
        let index = index.unwrap_or_else(|| {
            self.commands.push((scope, VecDeque::new()));
            self.commands.len() - 1
        });
        let list = &mut self.commands[index].1;
        list.retain(|c| c != command);
        list.push_front(command.into());
        list.truncate(MAX_COMMANDS);
    }

    /// Load the shell's own history once, in the background.
    fn load(&mut self, ctx: &Context, shell: &str) {
        let Some(path) = self.home.as_ref().and_then(|h| history::file(shell, h)) else {
            return;
        };
        match self.files.get(shell) {
            None => {
                let job = Job::start(ctx, blocking(move || Ok(history::read(&path))));
                self.files.insert(shell.into(), File::Loading(job));
            }
            Some(File::Loading(job)) => {
                if let Some(result) = job.poll() {
                    self.files
                        .insert(shell.into(), File::Ready(result.unwrap_or_default()));
                }
            }
            Some(File::Ready(_)) => (),
        }
    }
}

impl TerminalApp {
    /// Follow the command line of the focused terminal and look for a suggestion.
    pub(super) fn suggest(&mut self, ctx: &Context) {
        if !self.cfg.ai.enabled {
            self.suggestions.predictors.clear();
            return;
        }
        let sessions: Vec<u64> = self
            .desk
            .panes
            .values()
            .filter_map(|p| Some(p.session.as_ref().ok()?.serial))
            .collect();
        self.suggestions
            .predictors
            .retain(|serial, _| sessions.contains(serial));
        let now = Instant::now();
        let focused = self
            .last_focus
            .and_then(|id| Some((id, self.desk.panes.get(&id)?)))
            .filter(|(_, p)| !matches!(p.target, Target::Remote(Protocol::Sftp, _)))
            .and_then(|(id, p)| Some((id, &p.target, p.session.as_ref().ok()?)));
        let serial = focused.map(|(_, _, s)| s.serial);
        for (other, predictor) in &mut self.suggestions.predictors {
            if Some(*other) != serial {
                predictor.observe(None, now, |_, _| Vec::new());
            }
        }
        let Some((id, target, session)) = focused else {
            return;
        };
        let line = if self.preedit.is_empty() && session.grid.lock().grid().display_offset() == 0 {
            match session.console() {
                Console::Line(input) if input.at_end => Some(input),
                _ => None,
            }
        } else {
            None
        };
        let cfg = &self.cfg.ai;
        let mut shell = None;
        if let Target::Local(kind, ..) = target
            && cfg.history_prediction
            && cfg.shell_history
        {
            let name = kind.label();
            self.suggestions.load(ctx, &name);
            shell = Some(name);
        }
        let Suggestions {
            predictors,
            commands,
            files,
            paused,
            ..
        } = &mut self.suggestions;
        let predictor = predictors.entry(session.serial).or_default();
        if predictor.inputs != session.inputs.get() {
            // Pasted, or sent by another part of the window.
            predictor.typed(Edit::Other, now);
            predictor.inputs = session.inputs.get();
        }
        let scope = Scope::from(target);
        let settled =
            predictor.observe(line.as_ref().map(|i| i.text.as_str()), now, |p, prefix| {
                if !cfg.history_prediction
                    || prefix.chars().count() < usize::from(self.cfg.interface.completion_after)
                {
                    return Vec::new();
                }
                let cached = commands
                    .iter()
                    .filter(|(s, _)| *s == scope)
                    .flat_map(|(_, list)| list);
                let file = match shell.as_ref().and_then(|name| files.get(name)) {
                    Some(File::Ready(list)) => list.as_slice(),
                    _ => &[],
                };
                let output = session.completed_output(OUTPUT_ROWS, |text| safety::redact(&text));
                let removed = Removed::new(
                    &output,
                    p.recent.iter().chain(cached.clone()).map(String::as_str),
                );
                let found = history::search(
                    prefix,
                    p.recent
                        .iter()
                        .chain(cached)
                        .map(String::as_str)
                        .chain(self.command_bar.commands(&scope))
                        .chain(file.iter().map(String::as_str))
                        .filter(|c| !(c.starts_with(prefix) && removed.stale(c))),
                );
                if !found.is_empty() {
                    return found;
                }
                let directory = match target {
                    Target::Local(..) => session.directory(),
                    Target::Remote(..) => None,
                };
                history::complete_word(
                    prefix,
                    &output,
                    // Only local names can be checked. A missing one must not
                    // take Tab from the shell.
                    |name| {
                        !removed.contains(name)
                            && directory
                                .as_ref()
                                .is_none_or(|dir| PathBuf::from(dir).join(name).exists())
                    },
                )
            });
        if !settled {
            ctx.request_repaint_after(SETTLE);
            return;
        }
        if std::mem::take(&mut predictor.failed) {
            *paused = Some(now + RETRY);
        }
        if self.cfg.private_commands || paused.is_some_and(|until| now < until) {
            return;
        }
        // A model only sees a line that the shell itself reported.
        let Some(input) = line.filter(|i| i.confirmed) else {
            return;
        };
        let Some(wait) = predictor.due(now, Duration::from_millis(cfg.delay.into())) else {
            return;
        };
        let local = (cfg.local_prediction && !cfg.local_model.trim().is_empty())
            .then(|| cfg.local_endpoint().ok())
            .flatten();
        let cloud = (cfg.cloud_prediction && cfg.configured())
            .then(|| cfg.endpoint().ok())
            .flatten();
        if local.is_none() && cloud.is_none() {
            return;
        }
        if !wait.is_zero() {
            ctx.request_repaint_after(wait);
            return;
        }
        let shared = cfg.share_context.then(|| Shared {
            directory: session.directory(),
            recent_commands: predictor.recent.iter().take(10).cloned().collect(),
            last_exit_status: session.last_exit(),
            ..Default::default()
        });
        let facts = self.facts(id);
        let vault = self.assistant.vault.clone();
        let line = input.text;
        let job = Job::start(ctx, async move {
            let (environment, _) = facts.resolve(shared, false).await;
            let mut result = Ok(Vec::new());
            for endpoint in [local, cloud].into_iter().flatten() {
                let (vault, base) = (vault.clone(), endpoint.base.clone());
                let attempt = async {
                    let key = blocking(move || vault.get(&base)).await?;
                    let provider = connect(endpoint, key)?;
                    context::predict(provider, environment.clone(), line.clone()).await
                };
                result = attempt.await;
                if result.as_ref().is_ok_and(|found| !found.is_empty()) {
                    break;
                }
            }
            result
        });
        if let Some(predictor) = self.suggestions.predictors.get_mut(&serial.unwrap_or(0)) {
            predictor.ask(job);
        }
    }

    /// Return false when the original key still belongs to the shell.
    pub(super) fn use_prediction(&mut self, action: shortcuts::Prediction) -> bool {
        use shortcuts::Prediction;
        if !self.cfg.ai.enabled {
            return false;
        }
        let Some(session) = self
            .desk
            .active()
            .and_then(|pane| pane.session.as_ref().ok())
        else {
            return false;
        };
        let Some(predictor) = self.suggestions.predictors.get_mut(&session.serial) else {
            return false;
        };
        let Some(suffix) = predictor.suffix().map(str::to_owned) else {
            return false;
        };
        // The shell may have moved on since the last frame.
        if predictor.inputs != session.inputs.get()
            || !matches!(session.console(), Console::Line(i) if i.at_end && predictor.follows(&i.text))
        {
            return false;
        }
        if action == Prediction::Accept {
            session.input(suffix.clone().into_bytes());
            predictor.typed(Edit::Text(&suffix), Instant::now());
            predictor.inputs = session.inputs.get();
            self.blink_start = Instant::now();
        } else if action == Prediction::Dismiss {
            predictor.dismiss();
        } else if predictor.position().1 > 1 {
            predictor.cycle(if action == Prediction::Next { 1 } else { -1 });
        } else {
            return false;
        }
        true
    }

    pub(super) fn type_key(&mut self, key: Key, modifiers: egui::Modifiers, bytes: Vec<u8>) {
        let edit = match key {
            Key::Backspace if modifiers.is_none() => Edit::Backspace,
            Key::Enter => Edit::Submit,
            _ => Edit::Other,
        };
        if key == Key::Enter {
            self.record_line();
        }
        self.type_bytes(bytes, edit);
    }

    /// Returns true when the text opened the assistant instead.
    pub(super) fn type_text(&mut self, ctx: &Context, text: &str) -> bool {
        if self.assistant_prefix(ctx, text) {
            return true;
        }
        let edit = if text.chars().any(char::is_control) {
            Edit::Other
        } else {
            Edit::Text(text)
        };
        self.type_bytes(text.as_bytes().to_vec(), edit);
        false
    }

    fn type_bytes(&mut self, bytes: Vec<u8>, edit: Edit<'_>) {
        if bytes.is_empty() {
            return;
        }
        let known = self
            .active()
            .map(|s| (s.serial, s.inputs.get()))
            .filter(|_| self.cfg.ai.enabled);
        self.input(bytes);
        if let Some((serial, before)) = known
            && let Some(after) = self.active().map(|s| s.inputs.get())
            && let Some(predictor) = self.suggestions.predictors.get_mut(&serial)
        {
            let edit = if predictor.inputs == before {
                edit
            } else {
                Edit::Other
            };
            predictor.typed(edit, Instant::now());
            predictor.inputs = after;
        }
    }

    /// The visible line of the active shell, if everything typed so far is in it.
    pub(super) fn settled_line(&self) -> Option<crate::session::Input> {
        let session = self.active()?;
        let predictor = self.suggestions.predictors.get(&session.serial)?;
        match session.console() {
            Console::Line(input)
                if input.at_end
                    && predictor.inputs == session.inputs.get()
                    && predictor.settled(&input.text, Instant::now()) =>
            {
                Some(input)
            }
            _ => None,
        }
    }

    /// Remember the echoed line that Enter is about to submit.
    fn record_line(&mut self) {
        if !self.cfg.ai.enabled || self.cfg.private_commands {
            return;
        }
        let Some(pane) = self.desk.active() else {
            return;
        };
        let Ok(session) = &pane.session else {
            return;
        };
        let line = match (self.settled_line(), session.console()) {
            (Some(input), _) => Some(input.text),
            // Enter often overtakes the last echoes, above all over SSH.
            (None, Console::Line(input)) if input.at_end => self
                .suggestions
                .predictors
                .get(&session.serial)
                .filter(|p| p.inputs == session.inputs.get())
                .and_then(|p| p.awaited(&input.text))
                .map(str::to_owned),
            _ => None,
        };
        if let Some(line) = line {
            self.suggestions
                .record(session.serial, &pane.target, line.trim_end());
        }
    }
}

#[cfg(test)]
impl Suggestions {
    pub fn is_paused(&self) -> bool {
        self.paused.is_some()
    }
}
