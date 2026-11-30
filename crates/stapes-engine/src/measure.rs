//! Measuring an unknown game's loudness, on its own thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use stapes_audio_win::{CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet, ProcessCapture};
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
            let result = measure(process_id, window, &thread_stop).map(|reading| {
                reading.map(|heard| {
                    if CAPTURE_HEARS_SESSION_VOLUME {
                        heard + -gain
                    } else {
                        heard
                    }
                })
            });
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

fn measure(process_id: u32, window: Duration, stop: &AtomicBool) -> Result<Option<Lufs>, String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let capture = ProcessCapture::start(process_id).map_err(|e| e.to_string())?;
    let format = Format {
        channels: CAPTURE_CHANNELS,
        sample_rate: CAPTURE_SAMPLE_RATE,
    };
    let mut meter = LoudnessMeter::new(format).map_err(|e| e.to_string())?;
    let give_up = window * 3;
    let mut failure = None;

    while !stop.load(Ordering::Relaxed) {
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
        if let Some(e) = failure.take() {
            return Err(e);
        }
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
