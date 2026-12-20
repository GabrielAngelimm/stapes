//! Hearing games, each on a thread of its own.
//!
//! Windows 10 lets a program hear another only once at a time: while one capture of a game is
//! open, a second one fails. So everyone who listens to a game shares one capture of it, and the
//! capture lets go of the game before anyone can hear it again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use stapes_audio_win::{AudioError, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet};
use stapes_core::{SessionId, Volume};
use stapes_loudness::Format;

use crate::audio::GameAudio;

/// The shape of what a listener hears.
pub(crate) const FORMAT: Format = Format {
    channels: CAPTURE_CHANNELS,
    sample_rate: CAPTURE_SAMPLE_RATE,
};

/// How often what a game played is collected: about 15 times a second, which is how often the
/// panel's meter moves. Windows holds no more than 200 ms of it.
pub(crate) const COLLECT_EVERY: Duration = Duration::from_millis(66);

/// How long a capture that has nothing to hear for waits: whoever listened is letting go of it.
const IDLE: Duration = Duration::from_millis(500);

/// How long to wait before listening again when Windows takes the sound away: an output that is
/// gone takes it along.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// What a game played since the last time.
pub(crate) struct Sound<'a> {
    /// Its samples in [`FORMAT`], as loud as the game plays them: before the mixer.
    pub(crate) samples: &'a [f32],
    /// Where its slider is in the mixer.
    pub(crate) slider: Volume,
}

/// What a listener does with what a game plays. It gets everything, bit by bit, and answers how
/// long to wait before the next one, or `None` when it heard enough.
type Job = Box<dyn FnMut(&Sound<'_>) -> Option<Duration> + Send>;

/// The captures of the games someone listens to: one for each, whoever listens to it.
#[derive(Default)]
pub(crate) struct Captures {
    /// By the session each game is heard through.
    by_session: RefCell<HashMap<SessionId, Weak<Capture>>>,
}

impl Captures {
    /// Starts hearing a game through `session`, for what `job` does with it, until the listener
    /// is dropped or the job heard enough.
    pub(crate) fn listen(
        &self,
        session: SessionId,
        audio: Arc<dyn GameAudio>,
        job: impl FnMut(&Sound<'_>) -> Option<Duration> + Send + 'static,
    ) -> Listener {
        let mut captures = self.by_session.borrow_mut();
        captures.retain(|_, capture| capture.strong_count() > 0);
        let capture = captures
            .get(&session)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                let capture = Arc::new(Capture::start(audio));
                captures.insert(session, Arc::downgrade(&capture));
                capture
            });
        let id = capture.add(Box::new(job));
        Listener { capture, id }
    }
}

/// Hears a game until it is dropped, or until its job heard enough.
pub(crate) struct Listener {
    capture: Arc<Capture>,
    id: u64,
}

impl Drop for Listener {
    fn drop(&mut self) {
        lock(&self.capture.jobs).remove(self.id);
    }
}

/// One capture of a game, on a thread of its own, and the jobs it hears for.
struct Capture {
    jobs: Arc<Mutex<Jobs>>,
    /// Wakes the thread up. Dropping it stops the thread.
    wake: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    fn start(audio: Arc<dyn GameAudio>) -> Self {
        let jobs = Arc::new(Mutex::new(Jobs::default()));
        let (wake, woken) = mpsc::channel();
        let thread = thread::spawn({
            let jobs = Arc::clone(&jobs);
            move || hear(audio, &jobs, &woken)
        });
        Self {
            jobs,
            wake: Some(wake),
            thread: Some(thread),
        }
    }

    fn add(&self, job: Job) -> u64 {
        let id = lock(&self.jobs).add(job);
        // So that the job hears from now on, and not only at the next turn.
        if let Some(wake) = &self.wake {
            let _ = wake.send(());
        }
        id
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        drop(self.wake.take());
        // Until the thread is done, Windows still counts the capture as open.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What a capture hears for.
#[derive(Default)]
struct Jobs {
    running: Vec<(u64, Job)>,
    last_id: u64,
}

impl Jobs {
    fn add(&mut self, job: Job) -> u64 {
        self.last_id += 1;
        self.running.push((self.last_id, job));
        self.last_id
    }

    fn remove(&mut self, id: u64) {
        self.running.retain(|(running, _)| *running != id);
    }

    /// Hands what the game played to every job. Returns how long to wait before the next time.
    fn hear(&mut self, sound: &Sound<'_>) -> Duration {
        let mut next = IDLE;
        self.running
            .retain_mut(|(_, job)| job(sound).inspect(|wait| next = next.min(*wait)).is_some());
        next
    }
}

/// A job that panicked left nothing half done: each one is whole between two sounds.
fn lock(jobs: &Mutex<Jobs>) -> MutexGuard<'_, Jobs> {
    jobs.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hears the game until the capture is dropped, starting over whenever Windows takes it away.
fn hear(audio: Arc<dyn GameAudio>, jobs: &Mutex<Jobs>, woken: &Receiver<()>) {
    let _com = match Com::init_mta() {
        Ok(com) => com,
        Err(error) => {
            tracing::error!(%error, "cannot hear the game");
            return;
        }
    };
    // Declared after COM to be let go of before it.
    let audio = audio;
    let mut warned = false;
    while let Err(error) = listen(&*audio, jobs, woken) {
        if warned {
            tracing::debug!(%error, "still cannot hear the game");
        } else {
            tracing::warn!(%error, "cannot hear the game; trying again");
            warned = true;
        }
        if !wait(woken, RETRY_AFTER) {
            return;
        }
    }
}

fn listen(
    audio: &dyn GameAudio,
    jobs: &Mutex<Jobs>,
    woken: &Receiver<()>,
) -> Result<(), AudioError> {
    let ears = audio.listen()?;
    let mut samples = Vec::new();
    loop {
        let slider = audio.volume()?;
        samples.clear();
        ears.drain(&mut |packet| undo_mixer(packet, slider, &mut samples))?;
        let sound = Sound {
            samples: &samples,
            slider,
        };
        let next = lock(jobs).hear(&sound);
        if !wait(woken, next) {
            return Ok(());
        }
    }
}

/// Adds a packet to `samples`, as loud as the game played it: Windows hands over what is left
/// after its slider in the mixer.
fn undo_mixer(packet: Packet<'_>, slider: Volume, samples: &mut Vec<f32>) {
    match packet {
        Packet::Samples(heard) if slider.get() > 0.0 => {
            samples.extend(heard.iter().map(|sample| sample / slider.get()));
        }
        // With the slider all the way down, there is no telling what the game plays.
        Packet::Samples(heard) => samples.resize(samples.len() + heard.len(), 0.0),
        Packet::Silence(frames) => {
            samples.resize(samples.len() + frames * usize::from(CAPTURE_CHANNELS), 0.0);
        }
    }
}

/// Waits for `time`, or until woken up. Returns whether the capture is still wanted.
fn wait(woken: &Receiver<()>, time: Duration) -> bool {
    woken.recv_timeout(time) != Err(RecvTimeoutError::Disconnected)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::Instant;

    use super::*;
    use crate::audio::fake::FakeAudio;

    #[test]
    fn the_game_is_heard_as_loud_as_it_plays() {
        let mut samples = Vec::new();
        let quarter = Volume::new(0.25);
        undo_mixer(Packet::Samples(&[0.1, -0.05]), quarter, &mut samples);
        undo_mixer(Packet::Silence(1), quarter, &mut samples);
        undo_mixer(Packet::Samples(&[0.1, 0.1]), Volume::new(0.0), &mut samples);
        assert_eq!(samples, [0.4, -0.2, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn everyone_who_listens_to_a_game_hears_it_through_one_capture() {
        let captures = Captures::default();
        let game = FakeAudio::new("game", 1.0);
        let (heard, hearing) = mpsc::channel();
        let job = |name: &'static str| {
            let heard = heard.clone();
            move |_: &Sound<'_>| {
                heard.send(name).ok()?;
                Some(COLLECT_EVERY)
            }
        };
        let session = SessionId::new(1);
        let first = captures.listen(session, game.clone(), job("first"));
        let second = captures.listen(session, game.clone(), job("second"));
        let mut who = HashSet::new();
        let give_up_at = Instant::now() + Duration::from_secs(10);
        while who.len() < 2 && Instant::now() < give_up_at {
            who.extend(hearing.recv_timeout(Duration::from_secs(1)));
        }
        assert_eq!(who, HashSet::from(["first", "second"]));
        assert_eq!(game.most_ears_at_once(), 1);

        drop(first);
        drop(second);
        assert_eq!(game.ears(), 0, "the game was not let go of");
        let third = captures.listen(session, game.clone(), job("third"));
        assert!(hearing.iter().any(|name| name == "third"));
        drop(third);
        assert_eq!(game.most_ears_at_once(), 1);
    }

    #[test]
    fn a_job_that_heard_enough_leaves_the_others_listening() {
        let captures = Captures::default();
        let game = FakeAudio::new("game", 1.0);
        let session = SessionId::new(1);
        let _done = captures.listen(session, game.clone(), |_: &Sound<'_>| None);
        let (heard, hearing) = mpsc::channel();
        let _going_on = captures.listen(session, game.clone(), move |_: &Sound<'_>| {
            heard.send(()).ok()?;
            Some(COLLECT_EVERY)
        });
        for _ in 0..3 {
            assert!(hearing.recv_timeout(Duration::from_secs(10)).is_ok());
        }
    }
}
