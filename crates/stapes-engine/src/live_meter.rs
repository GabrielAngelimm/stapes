//! The panel's live meter.

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use stapes_core::{Lufs, SessionId};
use stapes_loudness::{LoudnessError, LoudnessMeter};

use crate::audio::GameAudio;
use crate::events::EngineEvent;
use crate::listener::{FORMAT, Listener, Sound};

/// How often it reports: about 15 times a second.
const REPORT_EVERY: Duration = Duration::from_millis(66);

/// What a silent game reads: where the loudness standard stops counting.
const SILENCE: Lufs = Lufs::new(-70.0);

/// Starts reporting [`EngineEvent::Meter`] for a session while the game plays. Dropping the
/// listener stops it.
pub(crate) fn start(
    session: SessionId,
    audio: Arc<dyn GameAudio>,
    events: Sender<EngineEvent>,
) -> Result<Listener, LoudnessError> {
    let mut meter = LoudnessMeter::momentary_only(FORMAT)?;
    let mut was_silent = false;
    Ok(Listener::start(audio, move |sound: Sound<'_>| {
        if let Err(error) = meter.push(sound.samples) {
            tracing::error!(%error, "the live meter stopped");
            return None;
        }
        let now = meter.momentary().filter(|now| *now > SILENCE);
        // Silence is told once: it looks the same until the game plays again.
        if now.is_some() || !was_silent {
            let input = now.unwrap_or(SILENCE);
            let output = input + sound.slider.to_gain();
            let frame = EngineEvent::Meter {
                session,
                input,
                output,
            };
            events.send(frame).ok()?;
        }
        was_silent = now.is_none();
        Some(REPORT_EVERY)
    }))
}
