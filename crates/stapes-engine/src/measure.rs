//! Measuring an unknown game's loudness, on its own thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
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

/// A running measurement. Dropping it does not stop the thread: call [`Measurement::stop`].
pub(crate) struct Measurement {
    stop: Arc<AtomicBool>,
}

impl Measurement {
    /// Starts measuring `process_id`, which is playing at `gain` in the mixer.
    ///
    /// Reports [`EngineEvent::Measured`] once `window` of audio with sound was
    /// heard, or with `None` after `3 × window` of silence.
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
            let result = measure(process_id, window, &thread_stop)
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

/// Live loudness of one game for the panel's meter, while the panel is open.
pub(crate) struct LiveMeter {
    stop: Arc<AtomicBool>,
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
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        thread::spawn(move || {
            if let Err(error) = live(session, &audio, &events, &thread_stop) {
                tracing::debug!(%error, "live meter stopped");
            }
        });
        Self { stop }
    }

    /// Stops reporting.
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn live(
    session: SessionId,
    audio: &AudioSession,
    events: &Sender<EngineEvent>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(audio.process_id())?;
    while !stop.load(Ordering::Relaxed) {
        feed(&capture, &mut meter)?;
        if let Some(heard) = meter.momentary() {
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
        thread::sleep(METER_EVERY);
    }
    Ok(())
}

/// Starts capturing a process and a meter for its audio.
pub(crate) fn open_capture(process_id: u32) -> Result<(ProcessCapture, LoudnessMeter), String> {
    let capture = ProcessCapture::start(process_id).map_err(|e| e.to_string())?;
    let format = Format {
        channels: CAPTURE_CHANNELS,
        sample_rate: CAPTURE_SAMPLE_RATE,
    };
    let meter = LoudnessMeter::new(format).map_err(|e| e.to_string())?;
    Ok((capture, meter))
}

/// Moves everything captured since the last call into the meter.
pub(crate) fn feed(capture: &ProcessCapture, meter: &mut LoudnessMeter) -> Result<(), String> {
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
pub(crate) fn game_loudness(heard: Lufs, gain: Decibels) -> Lufs {
    if CAPTURE_HEARS_SESSION_VOLUME {
        heard + -gain
    } else {
        heard
    }
}

fn measure(process_id: u32, window: Duration, stop: &AtomicBool) -> Result<Option<Lufs>, String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (capture, mut meter) = open_capture(process_id)?;
    let give_up = window * 3;

    while !stop.load(Ordering::Relaxed) {
        feed(&capture, &mut meter)?;
        let heard = meter.heard();
        if heard >= window && meter.integrated().is_some() {
            return Ok(meter.integrated());
        }
        if heard >= give_up {
            return Ok(None);
        }
        thread::sleep(DRAIN_EVERY);
    }
    Ok(None)
}
