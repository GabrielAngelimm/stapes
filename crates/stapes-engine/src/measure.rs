//! Measuring how loud a game is.

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use stapes_core::{GameId, Reading};
use stapes_loudness::{GameMeter, LoudnessError};

use crate::audio::GameAudio;
use crate::events::EngineEvent;
use crate::listener::{COLLECT_EVERY, FORMAT, Listener, Sound};

/// How often a game that has been quiet for a while is checked on.
const CHECK_QUIET_EVERY: Duration = Duration::from_millis(500);

/// Starts measuring `game`, from what is `known` about it. Dropping the listener stops it.
///
/// Reports [`EngineEvent::Heard`] at each second of audible sound and
/// [`EngineEvent::Measured`] at each reading, and ends with the final one, however long that
/// takes.
pub(crate) fn start(
    game: GameId,
    audio: Arc<dyn GameAudio>,
    known: Option<Reading>,
    window: Duration,
    events: Sender<EngineEvent>,
) -> Result<Listener, LoudnessError> {
    let mut meter = GameMeter::new(FORMAT, window, known.map(|known| known.loudness))?;
    let mut reported = 0;
    Ok(Listener::start(audio, move |sound: Sound<'_>| {
        let reading = match meter.push(sound.samples) {
            Ok(reading) => reading,
            Err(error) => {
                tracing::error!(%game, %error, "cannot measure the game");
                return None;
            }
        };
        let audible = meter.audible();
        if audible.as_secs() != reported {
            reported = audible.as_secs();
            let game = game.clone();
            events.send(EngineEvent::Heard { game, audible }).ok()?;
        }
        if let Some(reading) = reading {
            let game = game.clone();
            events.send(EngineEvent::Measured { game, reading }).ok()?;
            if reading.is_final {
                return None;
            }
        }
        Some(if meter.is_resting() {
            CHECK_QUIET_EVERY
        } else {
            COLLECT_EVERY
        })
    }))
}
