//! One game's audio session while the engine manages it.

use std::sync::mpsc::Sender;
use std::time::Duration;

use stapes_audio_win::{AudioError, AudioSession};
use stapes_core::{Decibels, Session};

use crate::ceiling::{Ceiling, same_volume};
use crate::events::{EngineEvent, Opened};
use crate::knowledge::GameIdentity;
use crate::measure::Measurement;

/// A managed session: the domain's state, the Windows session it drives, and the player's
/// volume it must go back to.
pub(crate) struct Tracked {
    pub(crate) session: Session,
    pub(crate) identity: GameIdentity,
    /// Full path of the game's executable.
    pub(crate) executable: String,
    /// How much audible sound the running measurement has heard.
    pub(crate) heard: Duration,
    audio: AudioSession,
    /// The player's own mixer volume; Stapes' gain applies under it.
    ceiling: Ceiling,
    /// The gain last set in the mixer.
    applied: Decibels,
    /// Where the game's slider was last known to be.
    shown: f32,
    measurement: Option<Measurement>,
}

impl Tracked {
    /// Takes over a session the fast path opened, already at its first gain.
    pub(crate) fn new(opened: Opened) -> Self {
        let applied = opened.session.gain();
        Self {
            session: opened.session,
            identity: opened.identity,
            executable: opened.executable,
            heard: Duration::ZERO,
            audio: opened.audio,
            ceiling: opened.ceiling,
            applied,
            shown: opened.ceiling.amplitude(applied),
            measurement: None,
        }
    }

    /// The Windows session, for the live meter.
    pub(crate) const fn audio(&self) -> &AudioSession {
        &self.audio
    }

    /// Whether the game closed this session for good.
    pub(crate) fn is_closed(&self) -> bool {
        self.audio.is_expired()
    }

    /// What to remember so the player's volume can be put back whatever happens next: that
    /// volume, and where the slider is now.
    pub(crate) const fn volumes(&self) -> (Ceiling, f32) {
        (self.ceiling, self.shown)
    }

    /// Plays `gain` under the player's volume.
    pub(crate) fn set_gain(&mut self, gain: Decibels) -> Result<(), AudioError> {
        self.follow_player();
        self.ceiling.apply(&self.audio, gain)?;
        self.applied = gain;
        self.shown = self.ceiling.amplitude(gain);
        Ok(())
    }

    /// If the slider is not where it was left, the player moved it in the Windows mixer: that
    /// is their volume from now on. Returns whether it moved.
    pub(crate) fn follow_player(&mut self) -> bool {
        match self.audio.amplitude() {
            Ok(now) if !same_volume(now, self.shown) => {
                self.ceiling = Ceiling::from_slider(now, self.applied);
                self.shown = now;
                true
            }
            _ => false,
        }
    }

    /// Puts the player's own volume back in the mixer and stops listening.
    ///
    /// Works on a session that already closed too: Windows keeps the volume for the game's
    /// next opening once this is dropped. [`volumes`](Self::volumes) still tells what Stapes
    /// last played the game at: if Windows does not keep the volume given back, that is what
    /// the next opening shows, and it must not be taken for the player's choice.
    pub(crate) fn give_back(&mut self) -> Result<(), AudioError> {
        self.stop_measuring();
        self.follow_player();
        self.audio.set_amplitude(self.ceiling.get())
    }

    /// Starts listening to the game to learn its loudness, replacing any earlier attempt.
    pub(crate) fn start_measuring(&mut self, events: Sender<EngineEvent>) {
        self.stop_measuring();
        self.heard = Duration::ZERO;
        self.measurement = Some(Measurement::start(
            self.session.id(),
            self.audio.process_id(),
            // Capture hears the game under the mixer's volume: both the player's and Stapes'.
            Decibels::from_amplitude(self.shown),
            self.session.timing().measure_for,
            events,
        ));
    }

    /// Stops listening, if it still is.
    pub(crate) fn stop_measuring(&mut self) {
        if let Some(measurement) = self.measurement.take() {
            measurement.stop();
        }
    }

    /// Whether Stapes is listening to the game right now.
    pub(crate) const fn is_measuring(&self) -> bool {
        self.measurement.is_some()
    }
}
