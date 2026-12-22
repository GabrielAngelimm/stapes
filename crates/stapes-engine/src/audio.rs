//! A game's audio, as far as the engine needs it.
//!
//! The engine reaches the Windows mixer only through these traits, so its tests run it whole
//! with a game that only pretends to play.

use std::any::Any;
use std::time::Duration;

use stapes_audio_win::{AudioError, AudioSession, Packet, ProcessCapture, VolumeChange};
use stapes_core::Volume;
use stapes_win::process;

use crate::mixers;

/// Told each time someone other than Stapes moves a session's slider.
pub(crate) type OnVolumeChange = Box<dyn Fn(VolumeChange) + Send + Sync>;

/// One session in the Windows mixer, and the game behind it.
pub(crate) trait GameAudio: Send + Sync {
    /// Identifies the session among all the open ones.
    fn instance_id(&self) -> &str;

    /// Names the volume Windows keeps for the session between openings.
    fn volume_id(&self) -> &str;

    /// Where its slider is.
    fn volume(&self) -> Result<Volume, AudioError>;

    /// Moves its slider.
    fn set_volume(&self, volume: Volume) -> Result<(), AudioError>;

    /// Reports the changes Stapes does not make, until what it returns is dropped.
    fn watch_volume(&self, on_change: OnVolumeChange) -> Result<Box<dyn Any>, AudioError>;

    /// Whether the player is using a mixer, and so may be the one who is moving the slider.
    fn is_mixer_in_front(&self) -> bool;

    /// Whether the game closed the session for good.
    fn is_expired(&self) -> bool;

    /// Whether the game is still running.
    fn is_running(&self) -> bool;

    /// Starts hearing the game: every session it has, as loud as the mixer lets them play.
    fn listen(&self) -> Result<Box<dyn Ears>, AudioError>;
}

/// What a game plays.
pub(crate) trait Ears {
    /// Hands over, in order, what the game played since the last call. Windows keeps only the
    /// last 30 ms of it.
    fn drain(&self, sink: &mut dyn FnMut(Packet<'_>)) -> Result<(), AudioError>;

    /// Waits until the game played a little more, for `time` at most.
    fn wait(&self, time: Duration);
}

impl GameAudio for AudioSession {
    fn instance_id(&self) -> &str {
        self.instance_id()
    }

    fn volume_id(&self) -> &str {
        self.volume_id()
    }

    fn volume(&self) -> Result<Volume, AudioError> {
        self.volume()
    }

    fn set_volume(&self, volume: Volume) -> Result<(), AudioError> {
        self.set_volume(volume)
    }

    fn watch_volume(&self, on_change: OnVolumeChange) -> Result<Box<dyn Any>, AudioError> {
        let watch = self.watch_volume(move |change| {
            let by = mixers::who_changed(change.by, mixers::program_in_front);
            on_change(VolumeChange { by, ..change });
        })?;
        Ok(Box::new(watch))
    }

    fn is_mixer_in_front(&self) -> bool {
        mixers::is_one(mixers::program_in_front())
    }

    fn is_expired(&self) -> bool {
        self.is_expired()
    }

    fn is_running(&self) -> bool {
        process::executable_path(self.process_id()).is_some()
    }

    fn listen(&self) -> Result<Box<dyn Ears>, AudioError> {
        Ok(Box::new(ProcessCapture::start(self.process_id())?))
    }
}

impl Ears for ProcessCapture {
    fn drain(&self, sink: &mut dyn FnMut(Packet<'_>)) -> Result<(), AudioError> {
        self.drain(sink)
    }

    fn wait(&self, time: Duration) {
        self.wait(time);
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! A game that only pretends to play.

    use std::cell::Cell;
    use std::f32::consts::TAU;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use stapes_audio_win::ChangedBy;
    use stapes_core::Decibels;

    use super::*;

    /// One session of a pretend game. Its instance is also the name of its volume.
    pub(crate) struct FakeAudio {
        id: String,
        mixer: Arc<Mutex<Mixer>>,
        is_closed: AtomicBool,
        has_exited: AtomicBool,
    }

    struct Mixer {
        volume: Volume,
        on_change: Option<OnVolumeChange>,
        /// How loud the game plays before the mixer.
        loudness: Option<f32>,
        /// How many captures of the game are open, and the most that ever were at once.
        ears: usize,
        most_ears: usize,
        /// How long Windows takes to open a capture.
        opening_takes: Duration,
        /// Whether the player is using a mixer.
        is_in_use: bool,
        /// Whether Windows refuses to move the slider.
        refuses: bool,
    }

    impl FakeAudio {
        /// A session that opened with its slider at `volume`.
        pub(crate) fn new(id: &str, volume: f32) -> Arc<Self> {
            let mixer = Mixer {
                volume: Volume::new(volume),
                on_change: None,
                loudness: None,
                ears: 0,
                most_ears: 0,
                opening_takes: Duration::ZERO,
                is_in_use: false,
                refuses: false,
            };
            Arc::new(Self {
                id: id.to_owned(),
                mixer: Arc::new(Mutex::new(mixer)),
                is_closed: AtomicBool::new(false),
                has_exited: AtomicBool::new(false),
            })
        }

        /// Where the slider is.
        pub(crate) fn slider(&self) -> f32 {
            self.mixer.lock().unwrap().volume.get()
        }

        /// Someone other than Stapes moves the slider, and Windows says so.
        pub(crate) fn moved(&self, by: ChangedBy, volume: f32) {
            let mut mixer = self.mixer.lock().unwrap();
            mixer.volume = Volume::new(volume);
            mixer.report(by, volume);
        }

        /// The game moves its own slider, and Windows has not said so yet.
        pub(crate) fn moved_unreported(&self, volume: f32) {
            self.mixer.lock().unwrap().volume = Volume::new(volume);
        }

        /// Windows says, late, that the slider moved to `volume`.
        pub(crate) fn reported(&self, by: ChangedBy, volume: f32) {
            self.mixer.lock().unwrap().report(by, volume);
        }

        /// The game plays a steady tone this loud, in LUFS, from now on.
        pub(crate) fn play(&self, loudness: f32) {
            self.mixer.lock().unwrap().loudness = Some(loudness);
        }

        /// How many captures of the game are open.
        pub(crate) fn ears(&self) -> usize {
            self.mixer.lock().unwrap().ears
        }

        /// The most captures of the game that were ever open at once. Some versions of Windows
        /// refuse a second one.
        pub(crate) fn most_ears_at_once(&self) -> usize {
            self.mixer.lock().unwrap().most_ears
        }

        /// Windows takes this long to open each capture of the game.
        pub(crate) fn opens_captures_in(&self, time: Duration) {
            self.mixer.lock().unwrap().opening_takes = time;
        }

        /// The player goes to a mixer.
        pub(crate) fn mixer_in_front(&self) {
            self.mixer.lock().unwrap().is_in_use = true;
        }

        /// Windows refuses to move the slider from now on, as when the output is unplugged.
        pub(crate) fn refuse_volumes(&self) {
            self.mixer.lock().unwrap().refuses = true;
        }

        /// The game closes the session, and exits or goes on running.
        pub(crate) fn close(&self, exits: bool) {
            self.is_closed.store(true, Ordering::Relaxed);
            self.has_exited.store(exits, Ordering::Relaxed);
        }
    }

    impl Mixer {
        fn report(&self, by: ChangedBy, volume: f32) {
            if let Some(on_change) = &self.on_change {
                let volume = Volume::new(volume);
                on_change(VolumeChange { volume, by });
            }
        }
    }

    impl GameAudio for FakeAudio {
        fn instance_id(&self) -> &str {
            &self.id
        }

        fn volume_id(&self) -> &str {
            &self.id
        }

        fn volume(&self) -> Result<Volume, AudioError> {
            Ok(self.mixer.lock().unwrap().volume)
        }

        fn set_volume(&self, volume: Volume) -> Result<(), AudioError> {
            let mut mixer = self.mixer.lock().unwrap();
            if mixer.refuses {
                return Err(AudioError::Missing { what: "output" });
            }
            mixer.volume = volume;
            Ok(())
        }

        fn watch_volume(&self, on_change: OnVolumeChange) -> Result<Box<dyn Any>, AudioError> {
            self.mixer.lock().unwrap().on_change = Some(on_change);
            Ok(Box::new(()))
        }

        fn is_mixer_in_front(&self) -> bool {
            self.mixer.lock().unwrap().is_in_use
        }

        fn is_expired(&self) -> bool {
            self.is_closed.load(Ordering::Relaxed)
        }

        fn is_running(&self) -> bool {
            !self.has_exited.load(Ordering::Relaxed)
        }

        fn listen(&self) -> Result<Box<dyn Ears>, AudioError> {
            let opening_takes = self.mixer.lock().unwrap().opening_takes;
            thread::sleep(opening_takes);
            let mut mixer = self.mixer.lock().unwrap();
            mixer.ears += 1;
            mixer.most_ears = mixer.most_ears.max(mixer.ears);
            Ok(Box::new(FakeEars {
                played_at: Cell::new(mixer.volume),
                mixer: Arc::clone(&self.mixer),
            }))
        }
    }

    /// Hears half a second at a time, whenever asked. It played where the slider was the time
    /// before.
    struct FakeEars {
        mixer: Arc<Mutex<Mixer>>,
        played_at: Cell<Volume>,
    }

    /// In frames, at the capture's 48 kHz.
    const HALF_A_SECOND: u16 = 24_000;
    /// One cycle of a 1 kHz tone, likewise.
    const CYCLE: u16 = 48;

    impl Drop for FakeEars {
        fn drop(&mut self) {
            self.mixer.lock().unwrap().ears -= 1;
        }
    }

    impl Ears for FakeEars {
        fn drain(&self, sink: &mut dyn FnMut(Packet<'_>)) -> Result<(), AudioError> {
            let mixer = self.mixer.lock().unwrap();
            let volume = self.played_at.replace(mixer.volume);
            let Some(loudness) = mixer.loudness else {
                sink(Packet::Silence(HALF_A_SECOND.into()));
                return Ok(());
            };
            // At 1 kHz, a stereo tone with a peak of −23 dBFS reads −23 LUFS (EBU Tech 3341).
            let peak = Decibels::new(loudness).to_amplitude() * volume.get();
            let samples: Vec<f32> = (0..HALF_A_SECOND)
                .map(|frame| peak * (TAU * f32::from(frame % CYCLE) / f32::from(CYCLE)).sin())
                .flat_map(|sample| [sample; 2])
                .collect();
            sink(Packet::Samples(&samples));
            Ok(())
        }

        fn wait(&self, time: Duration) {
            thread::sleep(time);
        }
    }
}
