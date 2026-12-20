//! Hearing a game, on a thread of its own.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use stapes_audio_win::{AudioError, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet};
use stapes_core::Volume;
use stapes_loudness::Format;

use crate::audio::GameAudio;

/// The shape of what a listener hears.
pub(crate) const FORMAT: Format = Format {
    channels: CAPTURE_CHANNELS,
    sample_rate: CAPTURE_SAMPLE_RATE,
};

/// How often what the game played has to be collected: Windows holds no more than 200 ms of it.
pub(crate) const COLLECT_EVERY: Duration = Duration::from_millis(50);

/// Whether Windows hands over the game as the mixer lets it play, under the volume Stapes set.
///
/// `tests/capture_volume.rs`, in `stapes-audio-win`, confirms it on a PC with an output.
const HEARD_AFTER_THE_MIXER: bool = true;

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

/// Hears a game until it is dropped, or until it heard enough.
pub(crate) struct Listener {
    _running: Sender<()>,
}

impl Listener {
    /// Starts hearing a game. `on_sound` gets everything it plays, bit by bit, and answers how
    /// long to wait before the next one, or `None` when it heard enough.
    pub(crate) fn start(
        audio: Arc<dyn GameAudio>,
        mut on_sound: impl FnMut(Sound<'_>) -> Option<Duration> + Send + 'static,
    ) -> Self {
        let (running, stopped) = mpsc::channel();
        thread::spawn(move || {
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
            while let Err(error) = listen(&*audio, &stopped, &mut on_sound) {
                if warned {
                    tracing::debug!(%error, "still cannot hear the game");
                } else {
                    tracing::warn!(%error, "cannot hear the game; trying again");
                    warned = true;
                }
                if !wait(&stopped, RETRY_AFTER) {
                    return;
                }
            }
        });
        Self { _running: running }
    }
}

fn listen(
    audio: &dyn GameAudio,
    stopped: &Receiver<()>,
    on_sound: &mut impl FnMut(Sound<'_>) -> Option<Duration>,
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
        match on_sound(sound) {
            Some(next) if wait(stopped, next) => {}
            _ => return Ok(()),
        }
    }
}

/// Adds a packet to `samples`, as loud as the game played it.
fn undo_mixer(packet: Packet<'_>, slider: Volume, samples: &mut Vec<f32>) {
    match packet {
        Packet::Samples(heard) if !HEARD_AFTER_THE_MIXER => samples.extend_from_slice(heard),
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

/// Waits for `time`, or until the listener is dropped. Returns whether it is still wanted.
fn wait(stopped: &Receiver<()>, time: Duration) -> bool {
    // The other end never sends: the wait ends early only when it is dropped.
    stopped.recv_timeout(time) == Err(RecvTimeoutError::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_is_heard_as_loud_as_it_plays() {
        let mut samples = Vec::new();
        let quarter = Volume::new(0.25);
        undo_mixer(Packet::Samples(&[0.1, -0.05]), quarter, &mut samples);
        undo_mixer(Packet::Silence(1), quarter, &mut samples);
        undo_mixer(Packet::Samples(&[0.1, 0.1]), Volume::new(0.0), &mut samples);
        assert_eq!(samples, [0.4, -0.2, 0.0, 0.0, 0.0, 0.0]);
    }
}
