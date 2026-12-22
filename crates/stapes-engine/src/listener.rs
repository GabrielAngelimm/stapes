//! Hearing games, each on a thread of its own.
//!
//! Everyone who listens to a game shares one capture of it, which lets go of the game before
//! anyone can hear it again: a second capture would cost as much again, and some versions of
//! Windows refuse it. Letting go can take a while when Windows is still opening the capture, so
//! the next capture of the game waits for it, and not whoever stopped listening.
//!
//! Windows keeps only the last 30 ms of what a game plays, in packets of 10 ms. So while someone
//! wants to hear the game, its capture is read at each packet.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioError, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet};
use stapes_core::{SessionId, Volume};
use stapes_loudness::Format;

use crate::audio::{Ears, GameAudio};

/// The shape of what a listener hears.
pub(crate) const FORMAT: Format = Format {
    channels: CAPTURE_CHANNELS,
    sample_rate: CAPTURE_SAMPLE_RATE,
};

/// How often whoever listens hears what the game played: about 15 times a second, which is how
/// often the panel's meter moves.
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
    /// Where its slider was in the mixer.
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
    ending: Ending,
}

/// The threads of the captures nobody listens to any more, by session, until they let go of
/// their game.
type Ending = Arc<Mutex<HashMap<SessionId, JoinHandle<()>>>>;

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
                let capture = Arc::new(Capture::start(session, audio, &self.ending));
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
    session: SessionId,
    jobs: Arc<Mutex<Jobs>>,
    /// Wakes the thread up. Dropping it stops the thread.
    wake: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    ending: Ending,
}

impl Capture {
    /// Hears the game through `session`, once the capture before, if one is still letting go of
    /// it, is done.
    fn start(session: SessionId, audio: Arc<dyn GameAudio>, ending: &Ending) -> Self {
        let before = {
            let mut ending = lock(ending);
            ending.retain(|_, thread| !thread.is_finished());
            ending.remove(&session)
        };
        let jobs = Arc::new(Mutex::new(Jobs::default()));
        let (wake, woken) = mpsc::channel();
        let thread = thread::spawn({
            let jobs = Arc::clone(&jobs);
            move || {
                if let Some(before) = before {
                    let _ = before.join();
                }
                hear(audio, &jobs, &woken);
            }
        });
        Self {
            session,
            jobs,
            wake: Some(wake),
            thread: Some(thread),
            ending: Arc::clone(ending),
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
            lock(&self.ending).insert(self.session, thread);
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

/// A thread that panicked left nothing half done: each job is whole between two sounds, and the
/// threads that are ending are only kept and taken.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
    let mut heard = Vec::new();
    let mut lately = Lately::starting_at(audio.volume()?);
    loop {
        ears.drain(&mut |packet| keep(packet, &mut heard))?;
        let slider = lately.highest_with(audio.volume()?);
        undo_mixer(&mut heard, slider);
        let next = lock(jobs).hear(&Sound {
            samples: &heard,
            slider,
        });
        heard.clear();
        // A game at rest is only checked on, and what it plays in between is let go.
        let wanted = if next > COLLECT_EVERY {
            wait(woken, next)
        } else {
            collect(&*ears, woken, next, &mut heard)?
        };
        if !wanted {
            return Ok(());
        }
    }
}

/// Keeps what the game plays for `time`, as it plays it. Returns whether the capture is still
/// wanted.
fn collect(
    ears: &dyn Ears,
    woken: &Receiver<()>,
    time: Duration,
    heard: &mut Vec<f32>,
) -> Result<bool, AudioError> {
    let until = Instant::now() + time;
    loop {
        ears.wait(until.saturating_duration_since(Instant::now()));
        if woken.try_recv() == Err(TryRecvError::Disconnected) {
            return Ok(false);
        }
        if Instant::now() >= until {
            return Ok(true);
        }
        ears.drain(&mut |packet| keep(packet, heard))?;
    }
}

/// Adds a packet to what was heard.
fn keep(packet: Packet<'_>, heard: &mut Vec<f32>) {
    match packet {
        Packet::Samples(samples) => heard.extend_from_slice(samples),
        Packet::Silence(frames) => {
            heard.resize(heard.len() + frames * usize::from(CAPTURE_CHANNELS), 0.0);
        }
    }
}

/// Where a slider was the last times it was looked at: before the sound that was just heard,
/// after it, and once more for the up to 30 ms Windows holds on to it.
///
/// A sound may have been played before the slider went down. Taken for one played after, it seems
/// far louder than it was, and a tenth of a second of that spoils a whole measurement. Taken for
/// one played at the highest of these, it only seems quieter for a moment, which a measurement
/// does not mind.
struct Lately([Volume; 3]);

impl Lately {
    const fn starting_at(slider: Volume) -> Self {
        Self([slider; 3])
    }

    /// The highest the slider was, now that it is at `slider`.
    fn highest_with(&mut self, slider: Volume) -> Volume {
        self.0.rotate_right(1);
        self.0[0] = slider;
        let highest = self.0.iter().map(|slider| slider.get()).fold(0.0, f32::max);
        Volume::new(highest)
    }
}

/// Turns what was heard into what the game played: Windows hands over what is left after its
/// slider in the mixer.
fn undo_mixer(heard: &mut [f32], slider: Volume) {
    if slider.get() > 0.0 {
        for sample in heard {
            // One that is not a number would never leave the filters of a meter.
            let played = *sample / slider.get();
            *sample = if played.is_finite() { played } else { 0.0 };
        }
    } else {
        // With the slider all the way down, there is no telling what the game plays.
        heard.fill(0.0);
    }
}

/// Waits for `time`, or until woken up. Returns whether the capture is still wanted.
fn wait(woken: &Receiver<()>, time: Duration) -> bool {
    woken.recv_timeout(time) != Err(RecvTimeoutError::Disconnected)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashSet;

    use super::*;
    use crate::audio::fake::FakeAudio;

    #[test]
    fn the_game_is_heard_as_loud_as_it_plays() {
        let mut heard = Vec::new();
        keep(Packet::Samples(&[0.1, -0.05]), &mut heard);
        keep(Packet::Silence(1), &mut heard);
        undo_mixer(&mut heard, Volume::new(0.25));
        assert_eq!(heard, [0.4, -0.2, 0.0, 0.0]);
        undo_mixer(&mut heard, Volume::new(0.0));
        assert_eq!(heard, [0.0; 4]);

        let mut broken = vec![f32::NAN, f32::INFINITY, 0.5];
        undo_mixer(&mut broken, Volume::FULL);
        assert_eq!(broken, [0.0, 0.0, 0.5]);
    }

    #[test]
    fn a_slider_that_goes_down_counts_as_high_until_what_played_before_was_heard() {
        let mut lately = Lately::starting_at(Volume::new(0.5));
        let slider = [0.8, 0.1, 0.1, 0.1, 0.4].map(Volume::new);
        let highest = slider.map(|slider| lately.highest_with(slider));
        assert_eq!(highest, [0.8, 0.8, 0.8, 0.1, 0.4].map(Volume::new));
    }

    /// Hands a game over the way Windows does: in packets of 10 ms, keeping only the last three.
    struct LikeWindows {
        started: Instant,
        handed: Cell<u32>,
    }

    impl LikeWindows {
        const PACKET: Duration = Duration::from_millis(10);

        fn played(&self) -> u32 {
            u32::try_from(self.started.elapsed().as_millis() / Self::PACKET.as_millis()).unwrap()
        }
    }

    impl Ears for LikeWindows {
        fn drain(&self, sink: &mut dyn FnMut(Packet<'_>)) -> Result<(), AudioError> {
            let played = self.played();
            for _ in 0..(played - self.handed.get()).min(3) {
                sink(Packet::Silence(480));
            }
            self.handed.set(played);
            Ok(())
        }

        fn wait(&self, time: Duration) {
            let next = Self::PACKET * (self.played() + 1);
            thread::sleep(next.saturating_sub(self.started.elapsed()).min(time));
        }
    }

    #[test]
    fn all_the_game_plays_is_heard_though_windows_keeps_only_a_bit_of_it() {
        let ears = LikeWindows {
            started: Instant::now(),
            handed: Cell::new(0),
        };
        let (_wake, woken) = mpsc::channel();
        let mut heard = Vec::new();
        assert!(collect(&ears, &woken, Duration::from_millis(500), &mut heard).unwrap());
        // That is 50 packets. A busy computer may be late for a few.
        let packets = heard.len() / 960;
        assert!(packets >= 40, "{packets} packets heard");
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
        let third = captures.listen(session, game.clone(), job("third"));
        assert!(hearing.iter().any(|name| name == "third"));
        drop(third);
        assert_eq!(game.most_ears_at_once(), 1);
        assert!(is_let_go(&game), "the game was not let go of");
    }

    #[test]
    fn whoever_stops_listening_does_not_wait_for_windows() {
        let captures = Captures::default();
        let game = FakeAudio::new("game", 1.0);
        game.opens_captures_in(Duration::from_secs(1));
        let session = SessionId::new(1);
        let first = captures.listen(session, game.clone(), |_: &Sound<'_>| Some(COLLECT_EVERY));
        let stopping = Instant::now();
        drop(first);
        let waited = stopping.elapsed();
        assert!(waited < Duration::from_millis(100), "it waited {waited:?}");
        let (heard, hearing) = mpsc::channel();
        let second = captures.listen(session, game.clone(), move |_: &Sound<'_>| {
            heard.send(()).ok()?;
            Some(COLLECT_EVERY)
        });
        assert!(hearing.recv_timeout(Duration::from_secs(10)).is_ok());
        drop(second);
        assert_eq!(game.most_ears_at_once(), 1);
        assert!(is_let_go(&game), "the game was not let go of");
    }

    /// Waits for every capture of the game to let go of it.
    fn is_let_go(game: &FakeAudio) -> bool {
        let give_up_at = Instant::now() + Duration::from_secs(10);
        while game.ears() > 0 && Instant::now() < give_up_at {
            thread::sleep(Duration::from_millis(10));
        }
        game.ears() == 0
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
