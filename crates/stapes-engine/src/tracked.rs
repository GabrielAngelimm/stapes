//! One game's audio session while the engine manages it.

use std::any::Any;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioError, ChangedBy, Com, VolumeChange};
use stapes_core::{Decibels, Session, SessionId, Volume};

use crate::audio::GameAudio;
use crate::events::{EngineEvent, Opened};
use crate::knowledge::GameIdentity;
use crate::slider::{Moved, Slider};

/// How long the slider of a session that just opened is watched, on top of what Windows reports
/// (ADR 0015). A game can set its own volume as it opens and play a few milliseconds later, and
/// Windows took up to 670 ms to report such a change.
const WATCH_CLOSELY_FOR: Duration = Duration::from_secs(1);
/// How often, then. The quickest game seen plays 8 ms after it opens its audio.
const WATCH_EVERY: Duration = Duration::from_millis(1);

/// A managed session: the domain's state, the Windows session it drives, and its slider.
pub(crate) struct Tracked {
    pub(crate) identity: GameIdentity,
    pub(crate) session: Session,
    audio: Arc<dyn GameAudio>,
    slider: Slider,
    /// Who else moved the slider last, if that was not recorded yet.
    unrecorded: Option<ChangedBy>,
    /// The player said it is not a game, so it is on its way out.
    is_leaving: bool,
    /// Reports the changes Stapes did not make. `None` if Windows refused.
    _watch: Option<Box<dyn Any>>,
}

impl Tracked {
    /// Takes over a session the fast path opened, already at its first gain, and starts
    /// reporting its volume changes to `events`.
    pub(crate) fn new(opened: Opened, events: Sender<EngineEvent>) -> Self {
        let Opened {
            identity,
            audio,
            session,
            ceiling,
            ..
        } = opened;
        let id = session.id();
        let watch = audio.watch_volume(Box::new({
            let events = events.clone();
            move |change| {
                let session = id;
                let _ = events.send(EngineEvent::VolumeChanged { session, change });
            }
        }));
        if let Err(error) = &watch {
            tracing::warn!(game = %identity.title, %error, "cannot follow the game's volume");
        }
        let mut tracked = Self {
            slider: Slider::new(ceiling, session.gain()),
            identity,
            session,
            audio,
            unrecorded: None,
            is_leaving: false,
            _watch: watch.ok(),
        };
        // Windows will never report a change made before it was asked to. This early, it is the
        // game's.
        tracked.take_in_unreported();
        watch_closely(&tracked.audio, id, tracked.slider.shown(), events);
        tracked
    }

    /// The Windows session.
    pub(crate) fn audio(&self) -> &Arc<dyn GameAudio> {
        &self.audio
    }

    /// Where the session's slider is, and where it would be without Stapes.
    pub(crate) const fn slider(&self) -> &Slider {
        &self.slider
    }

    /// It is not a game after all: its volume glides back to the player's own, so it does not
    /// jump up, and then there is nothing left to manage.
    pub(crate) fn leave(&mut self, now: Duration) {
        self.is_leaving = true;
        self.session.ignore(now);
    }

    /// It is a game after all. If it was on its way out, it turns back from where it is, unless
    /// the player does not want it turned down anyway. Returns the gain to set, if it is a new
    /// one.
    pub(crate) fn stay(&mut self, is_ignored: bool, now: Duration) -> Option<Decibels> {
        let was_leaving = std::mem::take(&mut self.is_leaving);
        if !was_leaving || is_ignored {
            return None;
        }
        self.session.protect(now)
    }

    /// Whether it is on its way out, so nothing shows it any more.
    pub(crate) const fn is_leaving(&self) -> bool {
        self.is_leaving
    }

    /// Whether there is nothing left to manage: the game closed this session for good, or it was
    /// leaving and its volume is back.
    pub(crate) fn is_done(&self) -> bool {
        self.audio.is_expired() || (self.is_leaving && !self.session.is_gliding())
    }

    /// Plays `gain` under the player's volume. What Windows refuses did not happen, and nothing
    /// is to remember it as if it did.
    pub(crate) fn set_gain(&mut self, gain: Decibels) -> Result<(), AudioError> {
        self.audio
            .set_volume(self.slider.ceiling().with_gain(gain))?;
        self.slider.play(gain);
        Ok(())
    }

    /// Goes a step further in a glide, if there is one. Returns the gain to set, if it is a new
    /// one.
    ///
    /// Once the game closes the session, the glide ends where it is: the next opening may show
    /// the last volume it played at, and none of the ones after that (ADR 0010).
    pub(crate) fn glide(&mut self, now: Duration) -> Option<Decibels> {
        if self.session.is_gliding() && self.audio.is_expired() {
            self.session.stop_gliding();
        }
        self.session.tick(now)
    }

    /// Takes in the slider's position, in case the game moved it before Windows said so. With a
    /// mixer in front it may be the player, and only what Windows says tells the two apart.
    pub(crate) fn read_slider(&mut self) {
        if !self.audio.is_mixer_in_front() {
            self.take_in_unreported();
        }
    }

    fn take_in_unreported(&mut self) {
        if let Ok(volume) = self.audio.volume() {
            let by = ChangedBy::App;
            self.on_volume_changed(VolumeChange { volume, by });
        }
    }

    /// Takes in a change Stapes did not make (ADR 0011).
    pub(crate) fn on_volume_changed(&mut self, change: VolumeChange) {
        let game = &self.identity.title;
        let volume = change.volume;
        let left_at = self.slider.shown();
        match self.slider.on_change(change, self.session.target()) {
            Moved::No => return,
            Moved::ByPlayer => {
                // A step of a glide may have gone over it before Windows said so. If the slider
                // is anywhere else, the player is still dragging it.
                let is_undone = |now: Volume| now.is_same_as(left_at);
                if self.audio.volume().is_ok_and(is_undone)
                    && let Err(error) = self.audio.set_volume(volume)
                {
                    tracing::warn!(%game, %volume, %error, "the player's volume could not be put back");
                }
            }
            Moved::ByGame { back_to: None } => {}
            Moved::ByGame {
                back_to: Some(back_to),
            } => match self.audio.set_volume(back_to) {
                Ok(()) => {
                    tracing::debug!(%game, %volume, %back_to, "the game set its own volume; Stapes' gain is back under it");
                }
                Err(error) => {
                    tracing::warn!(%game, %volume, %error, "the game set its own volume, and the gain could not go back under it");
                }
            },
            Moved::ByGameForGood => {
                tracing::warn!(%game, %volume, "the game keeps setting its own volume; leaving it there");
            }
        }
        self.unrecorded = Some(change.by);
        self.session.moved_to(self.slider.gain());
    }

    /// Takes note of where the slider is. Returns who else moved it since the last time, if
    /// anyone did. Call it now and then: a slider being dragged changes dozens of times a second.
    pub(crate) fn settle(&mut self) -> Option<ChangedBy> {
        self.slider.settle();
        self.unrecorded.take()
    }

    /// Puts the player's own volume back in the mixer.
    ///
    /// Works on a session that already closed too: Windows keeps the volume for the game's
    /// next opening once this is dropped. [`slider`](Self::slider) still tells what Stapes
    /// last played the game at: if Windows does not keep the volume given back, that is what
    /// the next opening shows, and it must not be taken for the player's choice.
    pub(crate) fn give_back(&self) -> Result<(), AudioError> {
        self.audio.set_volume(self.slider.ceiling())
    }
}

/// Tells `events` each time the slider of a session that just opened moves away from `from`, for
/// [`WATCH_CLOSELY_FOR`]. Only the orchestrator knows whether Stapes moved it, so it reads the
/// slider again and decides.
fn watch_closely(
    audio: &Arc<dyn GameAudio>,
    session: SessionId,
    from: Volume,
    events: Sender<EngineEvent>,
) {
    let audio = Arc::clone(audio);
    thread::spawn(move || {
        let Ok(_com) = Com::init_mta() else {
            return;
        };
        let until = Instant::now() + WATCH_CLOSELY_FOR;
        let mut last = from;
        while Instant::now() < until {
            thread::sleep(WATCH_EVERY);
            let Ok(volume) = audio.volume() else {
                return;
            };
            if volume.is_same_as(last) {
                continue;
            }
            last = volume;
            if events.send(EngineEvent::SliderMoved { session }).is_err() {
                return;
            }
        }
    });
}
