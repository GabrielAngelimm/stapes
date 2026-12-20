//! One game's audio session while the engine manages it.

use std::sync::mpsc::Sender;
use std::time::Duration;

use stapes_audio_win::{AudioError, AudioSession, ChangedBy, VolumeChange, VolumeWatch};
use stapes_core::{Decibels, Phase, Session};

use crate::events::{EngineEvent, Opened};
use crate::knowledge::GameIdentity;
use crate::measure::Plan;
use crate::slider::{Moved, Slider};

/// A managed session: the domain's state, the Windows session it drives, and its slider.
pub(crate) struct Tracked {
    pub(crate) session: Session,
    pub(crate) identity: GameIdentity,
    audio: AudioSession,
    slider: Slider,
    /// Who else moved the slider last, if that was not recorded yet.
    unrecorded: Option<ChangedBy>,
    /// The player said it is not a game, so it is on its way out.
    leaving: bool,
    /// Reports the changes Stapes did not make. `None` if Windows refused.
    _watch: Option<VolumeWatch>,
}

impl Tracked {
    /// Takes over a session the fast path opened, already at its first gain, and starts
    /// reporting its volume changes to `events`.
    pub(crate) fn new(opened: Opened, events: Sender<EngineEvent>) -> Self {
        let session = opened.session.id();
        let watch = opened
            .audio
            .watch_volume(move |change| {
                let _ = events.send(EngineEvent::VolumeChanged { session, change });
            })
            .inspect_err(|error| {
                tracing::warn!(game = %opened.identity.title, %error, "cannot follow the game's volume");
            });
        let mut tracked = Self {
            slider: Slider::new(opened.ceiling, opened.session.gain()),
            session: opened.session,
            identity: opened.identity,
            audio: opened.audio,
            unrecorded: None,
            leaving: false,
            _watch: watch.ok(),
        };
        // A change made before Windows was asked to report them. So soon, it is the game's.
        if let Ok(amplitude) = tracked.audio.amplitude() {
            let by = ChangedBy::App;
            tracked.on_volume_changed(VolumeChange { amplitude, by });
        }
        tracked
    }

    /// The Windows session.
    pub(crate) const fn audio(&self) -> &AudioSession {
        &self.audio
    }

    /// Where the session's slider is, and where it would be without Stapes.
    pub(crate) const fn slider(&self) -> Slider {
        self.slider
    }

    /// It is not a game after all: its volume glides back to the player's own, so it does not
    /// jump up, and then there is nothing left to manage.
    pub(crate) fn leave(&mut self, now: Duration) {
        self.leaving = true;
        self.session.ignore(now);
    }

    /// Whether it is on its way out, so nothing shows it any more.
    pub(crate) const fn is_leaving(&self) -> bool {
        self.leaving
    }

    /// Whether there is nothing left to manage: the game closed this session for good, or it was
    /// leaving and its volume is back.
    pub(crate) fn is_done(&self) -> bool {
        let gliding = matches!(self.session.phase(), Phase::Ramping { .. });
        self.audio.is_expired() || (self.leaving && !gliding)
    }

    /// Plays `gain` under the player's volume.
    pub(crate) fn set_gain(&mut self, gain: Decibels) -> Result<(), AudioError> {
        self.audio.set_amplitude(self.slider.play(gain))
    }

    /// How to measure the game through this session.
    pub(crate) fn measurement_plan(&self) -> Plan {
        Plan {
            process_id: self.audio.process_id(),
            volume: self.slider.shown(),
            window: self.session.timing().measure_for,
        }
    }

    /// Takes in a change Stapes did not make (ADR 0011).
    pub(crate) fn on_volume_changed(&mut self, change: VolumeChange) {
        let moved = self.slider.on_change(change);
        if moved != Moved::No {
            self.unrecorded = Some(change.by);
        }
        let game = &self.identity.title;
        let volume = change.amplitude;
        match moved {
            Moved::No | Moved::ByPlayer => {}
            Moved::ByGame { back_to } => match self.audio.set_amplitude(back_to) {
                Ok(()) => {
                    tracing::info!(%game, volume, back_to, "the game set its own volume; Stapes' gain is back on it");
                }
                Err(error) => {
                    tracing::warn!(%game, volume, %error, "the game set its own volume, and the gain could not go back on it");
                }
            },
            Moved::ByGameForGood => {
                tracing::warn!(%game, volume, "the game keeps setting its own volume; leaving it there");
            }
        }
    }

    /// Who else moved the slider since the last call, if anyone did.
    pub(crate) const fn take_unrecorded(&mut self) -> Option<ChangedBy> {
        self.unrecorded.take()
    }

    /// Puts the player's own volume back in the mixer.
    ///
    /// Works on a session that already closed too: Windows keeps the volume for the game's
    /// next opening once this is dropped. [`slider`](Self::slider) still tells what Stapes
    /// last played the game at: if Windows does not keep the volume given back, that is what
    /// the next opening shows, and it must not be taken for the player's choice.
    pub(crate) fn give_back(&self) -> Result<(), AudioError> {
        self.audio.set_amplitude(self.slider.ceiling().get())
    }
}
