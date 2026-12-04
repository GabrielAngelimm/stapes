//! Measuring an unknown game's loudness, on its own thread.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use stapes_audio_win::{
    AudioSession, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet, ProcessCapture,
};
use stapes_core::{Decibels, GameId, Lufs, SessionId};
use stapes_loudness::{Format, LoudnessMeter};

use crate::events::EngineEvent;

/// Whether process capture hears the game after the mixer volume Stapes applied.
///
/// Phase 0, question 2 (`docs/research/fase-0.md`) confirms this on real
/// hardware. Until then the engine assumes it does, which matches how app
/// capture behaves in recording tools.
const CAPTURE_HEARS_SESSION_VOLUME: bool = true;

/// How often captured audio is drained (the capture buffer holds 200 ms).
const DRAIN_EVERY: Duration = Duration::from_millis(50);

/// The game's loudness, over the last 400 ms, below which a moment does not count
/// toward the measurement: loading screens, intros and faint ambience. Game menus and
/// matches sit around −20 to −30 LUFS. Rainbow Six Siege measured −50.5 LUFS on its
/// loading screen, and that reading would have left the game unprotected.
const AUDIBLE_FLOOR: Lufs = Lufs::new(-45.0);

/// A game quiet for this long (minimized, most of the time) is only checked on now and then,
/// until it plays again: what is lost in between does not count anyway.
const RESTS_AFTER: Duration = Duration::from_secs(5);
/// How often a quiet game is checked on.
const CHECK_QUIET_EVERY: Duration = Duration::from_millis(500);

/// How long to wait before listening again after Windows takes the capture away.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// What a measurement listens to, and for how long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Plan {
    /// The game's process. The capture hears all of its sessions together.
    pub(crate) process_id: u32,
    /// The mixer volume it plays at, from 0.0 to 1.0.
    pub(crate) volume: f32,
    /// How much audible sound it takes to trust the reading.
    pub(crate) window: Duration,
}

/// A running measurement. Dropping it stops it.
pub(crate) struct Measurement {
    _running: Sender<()>,
}

impl Measurement {
    /// Starts measuring `game`.
    ///
    /// Reports [`EngineEvent::Heard`] at each second of audible sound (louder than
    /// [`AUDIBLE_FLOOR`]), and [`EngineEvent::Measured`] once it heard enough of it, however
    /// long that takes.
    pub(crate) fn start(game: GameId, plan: Plan, events: Sender<EngineEvent>) -> Self {
        let (running, stopped) = mpsc::channel();
        thread::spawn(move || {
            let on_heard = |audible| {
                let game = game.clone();
                let _ = events.send(EngineEvent::Heard { game, audible });
            };
            let measured = persist(&stopped, || measure(plan, &stopped, &on_heard));
            if let Some(loudness) = measured {
                let _ = events.send(EngineEvent::Measured { game, loudness });
            }
        });
        Self { _running: running }
    }
}

/// Waits for `time`, or until what is running is dropped. Returns whether it still runs.
fn wait(stopped: &Receiver<()>, time: Duration) -> bool {
    // The other end never sends: the wait ends early only when it is dropped.
    stopped.recv_timeout(time) == Err(RecvTimeoutError::Timeout)
}

/// Runs `listen` again whenever it fails (an output that is gone takes the capture with it),
/// until it ends on its own or is stopped.
fn persist<T>(
    stopped: &Receiver<()>,
    mut listen: impl FnMut() -> Result<Option<T>, String>,
) -> Option<T> {
    let mut warned = false;
    loop {
        match listen() {
            Ok(ended) => return ended,
            Err(error) if warned => tracing::debug!(%error, "still cannot hear the game"),
            Err(error) => {
                tracing::warn!(%error, "cannot hear the game; trying again");
                warned = true;
            }
        }
        if !wait(stopped, RETRY_AFTER) {
            return None;
        }
    }
}

/// How often the live meter reports while the panel is open (about 15 per second).
const METER_EVERY: Duration = Duration::from_millis(66);

/// Live loudness of one game for the panel's meter, while the panel is open. Dropping it
/// stops the reports.
pub(crate) struct LiveMeter {
    _running: Sender<()>,
}

impl LiveMeter {
    /// Starts reporting [`EngineEvent::Meter`] for `session` about 15 times per second.
    ///
    /// `audio` is read for the gain in effect, so each frame reflects the volume
    /// actually applied at that moment.
    pub(crate) fn start(
        session: SessionId,
        audio: AudioSession,
        events: Sender<EngineEvent>,
    ) -> Self {
        let (running, stopped) = mpsc::channel();
        thread::spawn(move || persist(&stopped, || live(session, &audio, &events, &stopped)));
        Self { _running: running }
    }
}

fn live(
    session: SessionId,
    audio: &AudioSession,
    events: &Sender<EngineEvent>,
    stopped: &Receiver<()>,
) -> Result<Option<()>, String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(audio.process_id())?;
    while wait(stopped, METER_EVERY) {
        feed(&capture, &mut meter)?;
        let Some(heard) = meter.momentary() else {
            continue;
        };
        let gain = audio
            .amplitude()
            .map_or(Decibels::ZERO, Decibels::from_amplitude);
        let input = game_loudness(heard, gain);
        let frame = EngineEvent::Meter {
            session,
            input,
            output: input + gain,
        };
        if events.send(frame).is_err() {
            break;
        }
    }
    Ok(None)
}

/// Starts capturing a process and a meter for its audio.
fn open_capture(process_id: u32) -> Result<(ProcessCapture, LoudnessMeter), String> {
    let capture = ProcessCapture::start(process_id).map_err(|e| e.to_string())?;
    let format = Format {
        channels: CAPTURE_CHANNELS,
        sample_rate: CAPTURE_SAMPLE_RATE,
    };
    let meter = LoudnessMeter::new(format).map_err(|e| e.to_string())?;
    Ok((capture, meter))
}

/// Moves everything captured since the last call into the meter.
fn feed(capture: &ProcessCapture, meter: &mut LoudnessMeter) -> Result<(), String> {
    let mut failure = None;
    capture
        .drain(|packet| {
            let pushed = match packet {
                Packet::Samples(samples) => meter.push(samples),
                Packet::Silence(frames) => meter.push_silence(frames),
            };
            if let Err(e) = pushed {
                failure = Some(e.to_string());
            }
        })
        .map_err(|e| e.to_string())?;
    failure.map_or(Ok(()), Err)
}

/// The game's own loudness from what the capture heard at `gain`.
fn game_loudness(heard: Lufs, gain: Decibels) -> Lufs {
    if CAPTURE_HEARS_SESSION_VOLUME {
        heard + -gain
    } else {
        heard
    }
}

/// Listens until it heard enough audible sound. Returns the game's loudness, or `None` if
/// it was stopped before that.
fn measure(
    plan: Plan,
    stopped: &Receiver<()>,
    on_heard: &impl Fn(Duration),
) -> Result<Option<Lufs>, String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(plan.process_id)?;
    // Capture hears the game under the mixer's volume: both the player's and Stapes'.
    let gain = Decibels::from_amplitude(plan.volume);
    let mut progress = Progress::new(plan.window);
    loop {
        feed(&capture, &mut meter)?;
        let momentary = meter.momentary().map(|heard| game_loudness(heard, gain));
        if progress.update(meter.heard(), momentary) {
            on_heard(progress.audible);
        }
        // The integrated reading covers everything heard, but its relative gate already drops
        // the quiet blocks once the game plays at its real level.
        match meter.integrated() {
            Some(heard) if progress.is_enough() => return Ok(Some(game_loudness(heard, gain))),
            _ => {}
        }
        if !wait(stopped, progress.next_drain()) {
            return Ok(None);
        }
    }
}

/// How much of what a measurement heard was audible, so quiet stretches like loading
/// screens do not decide a game's loudness.
#[derive(Debug)]
struct Progress {
    window: Duration,
    /// Everything heard so far.
    heard: Duration,
    /// How much of it was audible.
    audible: Duration,
    /// How much was heard since the last audible moment.
    quiet: Duration,
}

impl Progress {
    const fn new(window: Duration) -> Self {
        Self {
            window,
            heard: Duration::ZERO,
            audible: Duration::ZERO,
            quiet: Duration::ZERO,
        }
    }

    /// Takes the meter's state after a drain: all the audio it `heard`, and the game's loudness
    /// over the last 400 ms. Returns whether one more second of audible sound is complete.
    fn update(&mut self, heard: Duration, momentary: Option<Lufs>) -> bool {
        let new_audio = heard.saturating_sub(self.heard);
        self.heard = heard;
        if momentary.is_none_or(|now| now < AUDIBLE_FLOOR) {
            self.quiet += new_audio;
            return false;
        }
        let before = self.audible.as_secs();
        self.audible += new_audio;
        self.quiet = Duration::ZERO;
        self.audible.as_secs() > before
    }

    /// Whether the game was heard for long enough to trust the reading.
    fn is_enough(&self) -> bool {
        self.audible >= self.window
    }

    /// How long until there is something new to hear.
    fn next_drain(&self) -> Duration {
        if self.quiet < RESTS_AFTER {
            DRAIN_EVERY
        } else {
            CHECK_QUIET_EVERY
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(20);

    /// Feeds `seconds` of audio at a steady loudness, a tenth of a second at a time. Returns
    /// how many seconds of it were reported as audible.
    fn play(progress: &mut Progress, seconds: u32, loudness: f32) -> usize {
        let tenth = Duration::from_millis(100);
        (0..seconds * 10)
            .filter(|_| progress.update(progress.heard + tenth, Some(Lufs::new(loudness))))
            .count()
    }

    #[test]
    fn a_game_playing_at_its_level_is_measured_after_one_window() {
        let mut progress = Progress::new(WINDOW);
        assert_eq!(play(&mut progress, 19, -24.0), 19);
        assert!(!progress.is_enough());
        assert_eq!(play(&mut progress, 1, -24.0), 1);
        assert!(progress.is_enough());
    }

    #[test]
    fn a_quiet_loading_screen_does_not_count() {
        let mut progress = Progress::new(WINDOW);
        assert_eq!(play(&mut progress, 40, -50.5), 0);
        play(&mut progress, 19, -24.0);
        assert!(!progress.is_enough());
        play(&mut progress, 1, -24.0);
        assert!(progress.is_enough());
    }

    #[test]
    fn a_game_left_minimized_for_an_hour_carries_on_where_it_was() {
        let mut progress = Progress::new(WINDOW);
        play(&mut progress, 12, -24.0);
        play(&mut progress, 3600, -120.0);
        assert!(!progress.is_enough());
        assert_eq!(play(&mut progress, 8, -24.0), 8);
        assert!(progress.is_enough());
    }

    #[test]
    fn a_quiet_game_is_checked_on_less_often_until_it_plays_again() {
        let mut progress = Progress::new(WINDOW);
        play(&mut progress, 4, -120.0);
        assert_eq!(progress.next_drain(), DRAIN_EVERY);
        play(&mut progress, 1, -120.0);
        assert_eq!(progress.next_drain(), CHECK_QUIET_EVERY);
        play(&mut progress, 1, -24.0);
        assert_eq!(progress.next_drain(), DRAIN_EVERY);
    }
}
