//! The inline suggestion of one terminal session.
use super::{Job, history};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub(crate) const SETTLE: Duration = Duration::from_millis(400);
const MAX_RECENT: usize = 500;
const MAX_CACHE: usize = 64;

/// What the user just typed, to tell an up-to-date line from one whose echo is
/// still on its way back from the shell.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Echo {
    Settled,
    Expect(String),
    /// Enter was sent. The next empty line is a new prompt.
    Submitted,
    Unknown,
}

pub(crate) enum Edit<'a> {
    Text(&'a str),
    Backspace,
    Submit,
    Other,
}

pub(crate) struct Predictor {
    line: Option<String>,
    changed: Instant,
    echo: Echo,
    touched: Instant,
    candidates: Vec<String>,
    index: usize,
    dismissed: bool,
    /// Commands echoed in this session, most recent first.
    pub recent: VecDeque<String>,
    cache: VecDeque<(String, Vec<String>)>,
    job: Option<Job<Vec<String>>>,
    asked: bool,
    /// The last request failed. Cleared by the caller, which decides when to try again.
    pub failed: bool,
    /// The session's input count that `echo` accounts for.
    pub inputs: u64,
}

impl Default for Predictor {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            line: None,
            changed: now,
            echo: Echo::Settled,
            touched: now,
            candidates: Vec::new(),
            index: 0,
            dismissed: false,
            recent: VecDeque::new(),
            cache: VecDeque::new(),
            job: None,
            asked: false,
            failed: false,
            inputs: 0,
        }
    }
}

impl Predictor {
    /// Input is on its way to the shell. Whatever was predicted is out of date.
    pub fn typed(&mut self, edit: Edit<'_>, now: Instant) {
        self.job = None;
        self.touched = now;
        let known = match (&self.echo, &self.line) {
            (Echo::Expect(text), _) => Some(text.clone()),
            (Echo::Settled, Some(line)) => Some(line.clone()),
            _ => None,
        };
        self.echo = match (edit, known) {
            (Edit::Text(text), Some(known)) => Echo::Expect(known + text),
            (Edit::Backspace, Some(mut known)) => {
                known.pop();
                Echo::Expect(known)
            }
            (Edit::Submit, _) => Echo::Submitted,
            _ => Echo::Unknown,
        };
    }

    /// Whether `line` includes everything typed so far. An unexpected edit, such
    /// as a shell abbreviation, is accepted once the line has been quiet for a while.
    pub fn settled(&self, line: &str, now: Instant) -> bool {
        match &self.echo {
            Echo::Settled => true,
            Echo::Expect(text) if text == line => true,
            Echo::Submitted if line.is_empty() => true,
            _ => now.duration_since(self.touched) >= SETTLE,
        }
    }

    /// The whole line, when `echoed` shows only the start of it so far. An empty
    /// echo proves nothing: the shell may be reading a password.
    pub fn awaited(&self, echoed: &str) -> Option<&str> {
        match &self.echo {
            Echo::Expect(text) if !echoed.is_empty() && text.starts_with(echoed) => Some(text),
            _ => None,
        }
    }

    /// Follow the visible command line. Returns false while its echo is pending.
    pub fn observe(
        &mut self,
        line: Option<&str>,
        now: Instant,
        search: impl FnOnce(&Self, &str) -> Vec<String>,
    ) -> bool {
        let Some(line) = line else {
            self.clear();
            return true;
        };
        if !self.settled(line, now) {
            return false;
        }
        self.echo = Echo::Settled;
        if self.line.as_deref() != Some(line) {
            self.clear();
            self.line = Some(line.into());
            self.changed = now;
            self.candidates = search(self, line);
            if self.candidates.is_empty()
                && let Some((_, cached)) = self.cache.iter().find(|(key, _)| key == line)
            {
                self.candidates.clone_from(cached);
                self.asked = true;
            }
        }
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            // A failure only means that there is no prediction.
            if let Ok(found) = result {
                if self.cache.len() == MAX_CACHE {
                    self.cache.pop_front();
                }
                self.cache.push_back((line.into(), found.clone()));
                self.candidates = found;
            } else {
                self.failed = true;
            }
        }
        true
    }

    fn clear(&mut self) {
        self.line = None;
        self.candidates.clear();
        self.index = 0;
        self.dismissed = false;
        self.job = None;
        self.asked = false;
    }

    /// Forget results that were computed with settings that no longer apply.
    pub fn reset(&mut self) {
        self.clear();
        self.cache.clear();
    }

    /// Escape dismisses all suggestions for this echo. A correction must
    /// not take the next Tab while waiting for the shell or after dismissal.
    pub fn allows_correction(&self, text: &str) -> bool {
        !self.dismissed && self.suffix().is_none() && self.settled(text, Instant::now())
    }

    /// The part of the suggestion that has not been typed.
    pub fn suffix(&self) -> Option<&str> {
        if self.dismissed || self.echo != Echo::Settled {
            return None;
        }
        self.candidates
            .get(self.index)?
            .strip_prefix(self.line.as_deref()?)
            .filter(|s| !s.is_empty())
    }

    /// Whether the suggestion still belongs to the visible command line.
    pub fn follows(&self, line: &str) -> bool {
        self.line.as_deref() == Some(line)
    }

    pub fn position(&self) -> (usize, usize) {
        (self.index + 1, self.candidates.len())
    }

    pub fn cycle(&mut self, step: isize) {
        let count = self.candidates.len() as isize;
        if count > 0 {
            self.index = (self.index as isize + step).rem_euclid(count) as usize;
        }
    }

    pub fn dismiss(&mut self) {
        self.dismissed = true;
        self.job = None;
        self.asked = true;
    }

    /// Time left before a model may be asked about the current line, if it should be.
    pub fn due(&self, now: Instant, delay: Duration) -> Option<Duration> {
        let line = self.line.as_deref()?;
        (self.echo == Echo::Settled
            && !self.asked
            && self.candidates.is_empty()
            && line.trim().chars().count() >= 3
            && !line.starts_with(char::is_whitespace)
            && !super::safety::sensitive(line))
        .then(|| delay.saturating_sub(now.duration_since(self.changed)))
    }

    pub fn ask(&mut self, job: Job<Vec<String>>) {
        self.asked = true;
        self.job = Some(job);
    }

    pub fn record(&mut self, command: &str) {
        let command = command.trim_end();
        if history::keep(command) {
            self.recent.retain(|c| c != command);
            self.recent.push_front(command.into());
            self.recent.truncate(MAX_RECENT);
        }
    }

    #[cfg(test)]
    pub fn asking(&self) -> bool {
        self.job.is_some()
    }
}
