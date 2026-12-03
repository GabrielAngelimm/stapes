//! Measuring an unknown game's loudness, on its own thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use stapes_audio_win::{
    AudioSession, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet, ProcessCapture,
};
use stapes_core::{Decibels, Lufs, SessionId};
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

/// How much audio to listen to, in measuring windows, before giving up on hearing
/// enough sound. Generous, because some games load for minutes.
const GIVE_UP_AFTER_WINDOWS: u32 = 15;

/// A running measurement. Dropping it does not stop the thread: call [`Measurement::stop`].
pub(crate) struct Measurement {
    stop: Arc<AtomicBool>,
}

impl Measurement {
    /// Starts measuring `process_id`, which is playing at `gain` in the mixer.
    ///
    /// Reports [`EngineEvent::Heard`] at each second of audible sound, and
    /// [`EngineEvent::Measured`] once `window` of audible sound was heard
    /// (louder than [`AUDIBLE_FLOOR`]), or with `None` after
    /// [`GIVE_UP_AFTER_WINDOWS`] windows of audio without that much.
    pub(crate) fn start(
        session: SessionId,
        process_id: u32,
        gain: Decibels,
        window: Duration,
        events: Sender<EngineEvent>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        thread::spawn(move || {
            let progress = Progress::new(window, gain);
            let on_heard = |audible| {
                let _ = events.send(EngineEvent::Heard { session, audible });
            };
            let result = measure(process_id, progress, &thread_stop, on_heard)
                .map(|reading| reading.map(|heard| game_loudness(heard, gain)));
            if !thread_stop.load(Ordering::Relaxed) {
                let _ = events.send(EngineEvent::Measured { session, result });
            }
        });
        Self { stop }
    }

    /// Asks the measuring thread to stop; it exits within one drain period.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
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
        thread::spawn(move || {
            if let Err(error) = live(session, &audio, &events, &stopped) {
                tracing::debug!(%error, "live meter stopped");
            }
        });
        Self { _running: running }
    }
}

fn live(
    session: SessionId,
    audio: &AudioSession,
    events: &Sender<EngineEvent>,
    stopped: &Receiver<()>,
) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(audio.process_id())?;
    // The other end never sends: the wait ends early only when the meter is dropped.
    while stopped.recv_timeout(METER_EVERY) == Err(RecvTimeoutError::Timeout) {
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
            return Ok(());
        }
    }
    Ok(())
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

fn measure(
    process_id: u32,
    mut progress: Progress,
    stop: &AtomicBool,
    on_heard: impl Fn(Duration),
) -> Result<Option<Lufs>, String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(process_id)?;

    while !stop.load(Ordering::Relaxed) {
        feed(&capture, &mut meter)?;
        let before = progress.audible;
        let verdict = progress.update(meter.heard(), meter.momentary(), meter.integrated());
        if progress.audible.as_secs() > before.as_secs() {
            on_heard(progress.audible);
        }
        match verdict {
            Verdict::Listening => thread::sleep(DRAIN_EVERY),
            Verdict::Done(heard) => return Ok(Some(heard)),
            Verdict::GiveUp => return Ok(None),
        }
    }
    Ok(None)
}

/// What a measurement should do after the latest audio.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Verdict {
    /// Not enough audible sound yet.
    Listening,
    /// Enough was heard: the integrated loudness, as captured.
    Done(Lufs),
    /// Too long without enough audible sound.
    GiveUp,
}

/// How much of what a measurement heard was audible, so quiet stretches like loading
/// screens do not decide a game's loudness.
///
/// The integrated reading still covers everything heard: its relative gate already
/// drops the quiet blocks once the game plays at its real level.
#[derive(Debug)]
struct Progress {
    window: Duration,
    give_up: Duration,
    gain: Decibels,
    audible: Duration,
    last_heard: Duration,
}

impl Progress {
    fn new(window: Duration, gain: Decibels) -> Self {
        Self {
            window,
            give_up: window * GIVE_UP_AFTER_WINDOWS,
            gain,
            audible: Duration::ZERO,
            last_heard: Duration::ZERO,
        }
    }

    /// Takes the meter's state after a drain: total audio `heard`, the loudness of
    /// the last 400 ms and the integrated loudness so far, both as captured.
    fn update(
        &mut self,
        heard: Duration,
        momentary: Option<Lufs>,
        integrated: Option<Lufs>,
    ) -> Verdict {
        let new_audio = heard.saturating_sub(self.last_heard);
        self.last_heard = heard;
        if momentary.is_some_and(|now| game_loudness(now, self.gain) >= AUDIBLE_FLOOR) {
            self.audible += new_audio;
        }
        match integrated {
            Some(reading) if self.audible >= self.window => Verdict::Done(reading),
            _ if heard >= self.give_up => Verdict::GiveUp,
            _ => Verdict::Listening,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Duration = Duration::from_secs(20);
    const SHIELD: Decibels = Decibels::new(-12.0);

    /// Feeds `seconds` of audio, starting at second `from`, at a steady loudness `game`
    /// (before the shield), a tenth of a second at a time. Returns the last verdict.
    fn play(progress: &mut Progress, from: u64, seconds: u64, game: f32) -> Verdict {
        let captured = Lufs::new(game) + SHIELD;
        let mut verdict = Verdict::Listening;
        for tenth in (from * 10 + 1)..=((from + seconds) * 10) {
            verdict = progress.update(
                Duration::from_millis(tenth * 100),
                Some(captured),
                Some(captured),
            );
            if verdict != Verdict::Listening {
                break;
            }
        }
        verdict
    }

    #[test]
    fn a_game_playing_at_its_level_is_measured_after_one_window() {
        let mut progress = Progress::new(WINDOW, SHIELD);
        assert_eq!(play(&mut progress, 0, 19, -24.0), Verdict::Listening);
        assert!(matches!(
            play(&mut progress, 19, 2, -24.0),
            Verdict::Done(_)
        ));
    }

    #[test]
    fn a_quiet_loading_screen_does_not_count() {
        let mut progress = Progress::new(WINDOW, SHIELD);
        assert_eq!(play(&mut progress, 0, 40, -50.5), Verdict::Listening);
        assert_eq!(play(&mut progress, 40, 19, -24.0), Verdict::Listening);
        assert!(matches!(
            play(&mut progress, 59, 2, -24.0),
            Verdict::Done(_)
        ));
    }

    #[test]
    fn the_floor_applies_to_the_game_not_to_the_shielded_capture() {
        // −40 LUFS from the game is audible, though the capture hears −52 behind the shield.
        let mut progress = Progress::new(WINDOW, SHIELD);
        assert!(matches!(
            play(&mut progress, 0, 21, -40.0),
            Verdict::Done(_)
        ));
    }

    #[test]
    fn too_long_without_enough_sound_gives_up() {
        let mut progress = Progress::new(WINDOW, SHIELD);
        let give_up = WINDOW.as_secs() * u64::from(GIVE_UP_AFTER_WINDOWS);
        assert_eq!(
            play(&mut progress, 0, give_up - 1, -60.0),
            Verdict::Listening
        );
        assert_eq!(play(&mut progress, give_up - 1, 2, -60.0), Verdict::GiveUp);
    }
}
