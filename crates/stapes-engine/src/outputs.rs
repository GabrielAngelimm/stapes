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
/// How long to wait before trying again when Windows refuses. At sign-in, its audio service may
/// start after Stapes.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// Starts watching every output there is now, until what it returns is dropped.
type Watch = Box<dyn Fn() -> Result<Box<dyn Any>, AudioError>>;

/// Keeps every output watched.
pub(crate) struct Outputs {
    watch: Watch,
    watcher: Option<Box<dyn Any>>,
    /// When to look at the outputs again without being told to.
    rescan_at: Option<Instant>,
    warned: bool,
}

impl Outputs {
    /// Brings every session on every output to the fast path.
    pub(crate) fn bringing_games_to(fast_path: FastPath, events: Sender<EngineEvent>) -> Self {
        Self::new(move || watch(&fast_path, &events))
    }

    /// Starts watching, or keeps trying to.
    pub(crate) fn new(watch: impl Fn() -> Result<Box<dyn Any>, AudioError> + 'static) -> Self {
        let mut outputs = Self {
            watch: Box::new(watch),
            watcher: None,
            rescan_at: None,
            warned: false,
        };
        outputs.rescan();
        outputs
    }

    /// Watches the outputs as they are now. Managed sessions carry on untouched; the others
    /// that are open get a chance to be.
    pub(crate) fn rescan(&mut self) {
        match (self.watch)() {
            // Only now the old one goes, so no session opens unseen in between.
            Ok(watcher) => {
                self.watcher = Some(watcher);
                self.warned = false;
            }
            Err(error) => {
                if !self.warned {
                    tracing::warn!(%error, "could not watch the audio outputs; trying again");
                    self.warned = true;
                }
                self.rescan_at = Some(Instant::now() + RETRY_AFTER);
            }
        }
    }

    /// Windows announced a change. What is there already is watched at once, because a game may
    /// be about to play on it, and again when the outputs settle.
    pub(crate) fn on_change(&mut self) {
        if self.rescan_at.is_none() {
            self.rescan();
        }
        self.rescan_at = Some(Instant::now() + SETTLES_IN);
    }

    /// How long until [`advance`](Self::advance) has something to do.
    pub(crate) fn next_work(&self) -> Option<Duration> {
        let at = self.rescan_at?;
        Some(at.saturating_duration_since(Instant::now()))
    }

    /// Does what is due by now.
    pub(crate) fn advance(&mut self) {
        if self.rescan_at.is_some_and(|at| Instant::now() >= at) {
            self.rescan_at = None;
            self.rescan();
        }
    }

    /// Stops watching: no session is reported from now on.
    pub(crate) fn close(&mut self) {
        self.watcher = None;
        self.rescan_at = None;
    }
}

/// Watches the outputs there are now. The sessions that are open already, of games that were
/// running before Stapes or that had not been recognized, get to the fast path too.
fn watch(fast_path: &FastPath, events: &Sender<EngineEvent>) -> Result<Box<dyn Any>, AudioError> {
    // First, so an output that comes up in between is not missed.
    let events = events.clone();
    let changes = DeviceWatcher::start(move || {
        let _ = events.send(EngineEvent::DevicesChanged);
    })
    .inspect_err(|error| tracing::warn!(%error, "new audio outputs will not be noticed"))
    .ok();
    let fresh_ones = fast_path.clone();
    let sessions = SessionWatcher::start(move |session, created_at| {
        fresh_ones.on_session(session, created_at, true);
    })?;
    for error in sessions.refusals() {
        tracing::warn!(%error, "an audio output could not be watched");
    }
    for session in sessions.existing_sessions() {
        fast_path.on_session(session, Instant::now(), false);
    }
    tracing::info!(
        outputs = sessions.device_count(),
        "watching the audio outputs"
    );
    Ok(Box::new((changes, sessions)))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    /// Writes down what happens to the watchers.
    #[derive(Clone, Default)]
    struct Diary {
        lines: Rc<RefCell<Vec<String>>>,
        started: Rc<Cell<u32>>,
        refuses: Rc<Cell<bool>>,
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

        fn watch(&self) -> Result<Box<dyn Any>, AudioError> {
            if self.refuses.get() {
                return Err(AudioError::Missing { what: "service" });
            }
            self.started.set(self.started.get() + 1);
            self.write(format!("{} starts", self.started.get()));
            Ok(Box::new(Watcher(self.started.get(), self.clone())))
        }
    }

    fn outputs(diary: &Diary) -> Outputs {
        let diary = diary.clone();
        Outputs::new(move || diary.watch())
    }

    #[test]
    fn a_new_output_is_watched_at_once_and_again_when_they_settle() {
        let diary = Diary::default();
        let mut outputs = outputs(&diary);
        assert_eq!(outputs.next_work(), None);
        for _ in 0..3 {
            outputs.on_change();
        }
        // The old watcher stops only after the new one started.
        assert_eq!(diary.read(), ["1 starts", "2 starts", "1 stops"]);

        outputs.advance();
        assert!(diary.read().is_empty());
        outputs.rescan_at = Some(Instant::now());
        outputs.advance();
        assert_eq!(diary.read(), ["3 starts", "2 stops"]);
        assert_eq!(outputs.next_work(), None);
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
    }

    #[test]
    fn an_audio_service_that_starts_late_is_waited_for() {
        let diary = Diary::default();
        diary.refuses.set(true);
        let mut outputs = outputs(&diary);
        assert!(outputs.next_work().is_some());
        diary.refuses.set(false);
        outputs.rescan_at = Some(Instant::now());
        outputs.advance();
        assert_eq!(diary.read(), ["1 starts"]);
    }
}
