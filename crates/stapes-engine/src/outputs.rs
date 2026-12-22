//! The audio outputs being watched, as they come and go.

use std::any::Any;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioError, DeviceWatcher, SessionWatcher};

use crate::events::EngineEvent;
use crate::fast_path::FastPath;

/// How long the outputs have to stay still after a change: Windows announces one physical
/// change as several, over a few hundred milliseconds.
const SETTLES_IN: Duration = Duration::from_millis(750);
/// How often they are looked at meanwhile, at most.
const RESCAN_EVERY: Duration = Duration::from_millis(100);
/// How long to wait before trying again when Windows refuses. At sign-in, its audio service may
/// start after Stapes. An output that goes on refusing is tried less and less often.
const RETRY_AFTER: Duration = Duration::from_secs(5);
const RETRY_AT_LEAST_EVERY: Duration = Duration::from_secs(60);

/// Starts watching every output there is now.
type Watch = Box<dyn Fn() -> Result<Watched, AudioError>>;

/// The outputs there were at one moment, watched until this is dropped.
pub(crate) struct Watched {
    count: usize,
    /// What Windows refused to watch.
    refusals: Vec<AudioError>,
    _watchers: Box<dyn Any>,
}

impl Watched {
    pub(crate) fn new(watchers: impl Any, count: usize, refusals: Vec<AudioError>) -> Self {
        Self {
            count,
            refusals,
            _watchers: Box::new(watchers),
        }
    }
}

/// Keeps every output watched.
pub(crate) struct Outputs {
    watch: Watch,
    watched: Option<Watched>,
    /// When they were last looked at.
    scanned_at: Instant,
    /// When to look at them again without being told to.
    rescan_at: Option<Instant>,
    /// When the ones that are changing should be still.
    settles_at: Option<Instant>,
    /// How many times in a row Windows refused any.
    refused: u32,
}

impl Outputs {
    /// Brings every session on every output to the fast path.
    pub(crate) fn bringing_games_to(fast_path: FastPath, events: Sender<EngineEvent>) -> Self {
        Self::new(move || watch(&fast_path, &events))
    }

    /// Starts watching, or keeps trying to.
    pub(crate) fn new(watch: impl Fn() -> Result<Watched, AudioError> + 'static) -> Self {
        let mut outputs = Self {
            watch: Box::new(watch),
            watched: None,
            scanned_at: Instant::now(),
            rescan_at: None,
            settles_at: None,
            refused: 0,
        };
        outputs.rescan();
        outputs
    }

    /// Watches the outputs as they are now, and tries again later if Windows refuses any.
    /// Managed sessions carry on untouched; the others that are open get a chance to be.
    pub(crate) fn rescan(&mut self) {
        self.scanned_at = Instant::now();
        let refusals = match (self.watch)() {
            Ok(mut now) => {
                if self.watched.as_ref().map(|before| before.count) != Some(now.count) {
                    tracing::info!(outputs = now.count, "watching the audio outputs");
                }
                let refusals = std::mem::take(&mut now.refusals);
                // Only now the old watchers go, so no session opens unseen in between.
                self.watched = Some(now);
                refusals
            }
            Err(error) => vec![error],
        };
        if refusals.is_empty() {
            self.refused = 0;
            return;
        }
        if self.refused == 0 {
            for error in refusals {
                tracing::warn!(%error, "an audio output could not be watched; trying again");
            }
        }
        let wait = RETRY_AFTER.saturating_mul(2_u32.saturating_pow(self.refused));
        self.refused = self.refused.saturating_add(1);
        let retry_at = self.scanned_at + wait.min(RETRY_AT_LEAST_EVERY);
        self.rescan_at = Some(self.rescan_at.map_or(retry_at, |at| at.min(retry_at)));
    }

    /// Windows announced a change. What is there already is watched at once, because a game may
    /// be about to play on it, and again when the outputs settle.
    pub(crate) fn on_change(&mut self) {
        self.settles_at = Some(Instant::now() + SETTLES_IN);
        self.rescan_at = Some(self.scanned_at + RESCAN_EVERY);
        self.advance();
    }

    /// How long until [`advance`](Self::advance) has something to do.
    pub(crate) fn next_work(&self) -> Option<Duration> {
        let at = self.rescan_at?;
        Some(at.saturating_duration_since(Instant::now()))
    }

    /// Does what is due by now.
    pub(crate) fn advance(&mut self) {
        if self.rescan_at.is_some_and(|at| Instant::now() >= at) {
            self.rescan_at = self.settles_at.take();
            self.rescan();
        }
    }

    /// Stops watching: no session is reported from now on.
    pub(crate) fn close(&mut self) {
        self.watched = None;
        self.rescan_at = None;
        self.settles_at = None;
    }
}

/// Watches the outputs there are now. The sessions that are open already, of games that were
/// running before Stapes or that had not been recognized, get to the fast path too.
fn watch(fast_path: &FastPath, events: &Sender<EngineEvent>) -> Result<Watched, AudioError> {
    // First, so an output that comes up in between is not missed.
    let events = events.clone();
    let changes = DeviceWatcher::start(move || {
        let _ = events.send(EngineEvent::DevicesChanged);
    });
    let fresh_ones = fast_path.clone();
    let mut sessions = SessionWatcher::start(move |session, created_at| {
        fresh_ones.on_session(session, created_at, true);
    })?;
    for session in sessions.existing_sessions() {
        fast_path.on_session(session, Instant::now(), false);
    }
    let mut refusals = sessions.take_refusals();
    let changes = changes.map_err(|error| refusals.push(error)).ok();
    let count = sessions.device_count();
    Ok(Watched::new((changes, sessions), count, refusals))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    const REFUSAL: AudioError = AudioError::Missing { what: "service" };

    /// Writes down what happens to the watchers.
    #[derive(Clone, Default)]
    struct Diary {
        lines: Rc<RefCell<Vec<String>>>,
        started: Rc<Cell<u32>>,
        /// Windows refuses everything.
        refuses: Rc<Cell<bool>>,
        /// Windows refuses one output.
        refuses_one: Rc<Cell<bool>>,
    }

    struct Watcher(u32, Diary);

    impl Drop for Watcher {
        fn drop(&mut self) {
            self.1.write(format!("{} stops", self.0));
        }
    }

    impl Diary {
        fn write(&self, line: String) {
            self.lines.borrow_mut().push(line);
        }

        fn read(&self) -> Vec<String> {
            self.lines.take()
        }

        fn watch(&self) -> Result<Watched, AudioError> {
            if self.refuses.get() {
                return Err(REFUSAL);
            }
            self.started.set(self.started.get() + 1);
            self.write(format!("{} starts", self.started.get()));
            let watcher = Watcher(self.started.get(), self.clone());
            let refusal = self.refuses_one.get().then_some(REFUSAL);
            Ok(Watched::new(watcher, 1, refusal.into_iter().collect()))
        }
    }

    fn outputs(diary: &Diary) -> Outputs {
        let diary = diary.clone();
        Outputs::new(move || diary.watch())
    }

    /// Lets some time go by.
    fn wait(outputs: &mut Outputs, time: Duration) {
        let due = outputs.rescan_at.iter_mut().chain(&mut outputs.settles_at);
        for at in due.chain([&mut outputs.scanned_at]) {
            *at = at.checked_sub(time).unwrap();
        }
        outputs.advance();
    }

    #[test]
    fn a_new_output_is_watched_at_once_and_again_when_they_settle() {
        let diary = Diary::default();
        let mut outputs = outputs(&diary);
        assert_eq!(outputs.next_work(), None);
        wait(&mut outputs, RETRY_AFTER);
        assert_eq!(diary.read(), ["1 starts"]);

        outputs.on_change();
        // The old watcher stops only after the new one started.
        assert_eq!(diary.read(), ["2 starts", "1 stops"]);
        wait(&mut outputs, SETTLES_IN);
        assert_eq!(diary.read(), ["3 starts", "2 stops"]);
        assert_eq!(outputs.next_work(), None);
    }

    #[test]
    fn each_step_of_a_change_is_watched_but_not_one_by_one() {
        let diary = Diary::default();
        let mut outputs = outputs(&diary);
        wait(&mut outputs, RETRY_AFTER);
        for _ in 0..3 {
            outputs.on_change();
        }
        assert_eq!(diary.read(), ["1 starts", "2 starts", "1 stops"]);
        // The output the game is about to use may only have come with the last one.
        wait(&mut outputs, RESCAN_EVERY);
        assert_eq!(diary.read(), ["3 starts", "2 stops"]);
        wait(&mut outputs, RESCAN_EVERY);
        assert!(diary.read().is_empty());
        wait(&mut outputs, SETTLES_IN);
        assert_eq!(diary.read(), ["4 starts", "3 stops"]);
        assert_eq!(outputs.next_work(), None);
    }

    #[test]
    fn an_output_windows_refuses_is_tried_again_while_the_others_are_watched() {
        let diary = Diary::default();
        diary.refuses_one.set(true);
        let mut outputs = outputs(&diary);
        assert_eq!(diary.read(), ["1 starts"]);
        wait(&mut outputs, RETRY_AFTER);
        assert_eq!(diary.read(), ["2 starts", "1 stops"]);
        diary.refuses_one.set(false);
        wait(&mut outputs, RETRY_AFTER * 2);
        assert_eq!(diary.read(), ["3 starts", "2 stops"]);
        assert_eq!(outputs.next_work(), None);
    }

    #[test]
    fn an_output_that_goes_on_refusing_is_tried_less_and_less_often() {
        let diary = Diary::default();
        diary.refuses_one.set(true);
        let mut outputs = outputs(&diary);
        let mut waits = Vec::new();
        for _ in 0..6 {
            let next = outputs.next_work().unwrap();
            waits.push(next.as_secs_f64().round());
            wait(&mut outputs, next);
        }
        assert_eq!(waits, [5.0, 10.0, 20.0, 40.0, 60.0, 60.0]);

        diary.refuses_one.set(false);
        outputs.rescan();
        diary.refuses_one.set(true);
        outputs.rescan();
        assert!(outputs.next_work().is_some_and(|next| next <= RETRY_AFTER));
    }

    #[test]
    fn what_is_watched_stays_watched_when_windows_refuses() {
        let diary = Diary::default();
        let mut outputs = outputs(&diary);
        diary.read();
        diary.refuses.set(true);
        outputs.rescan();
        assert!(diary.read().is_empty());
        assert!(outputs.next_work().is_some_and(|wait| wait <= RETRY_AFTER));
        // A change does not have to wait for that.
        outputs.on_change();
        assert!(outputs.next_work().is_some_and(|wait| wait <= SETTLES_IN));
    }

    #[test]
    fn an_audio_service_that_starts_late_is_waited_for() {
        let diary = Diary::default();
        diary.refuses.set(true);
        let mut outputs = outputs(&diary);
        assert!(outputs.next_work().is_some());
        diary.refuses.set(false);
        wait(&mut outputs, RETRY_AFTER);
        assert_eq!(diary.read(), ["1 starts"]);
    }
}
