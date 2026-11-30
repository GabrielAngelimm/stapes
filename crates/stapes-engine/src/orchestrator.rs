//! The orchestrator: the one thread that owns every session.
//!
//! It receives events, asks the pure core what to do, and executes the
//! resulting effects against Windows and the database. Only this thread
//! touches session state, so the domain needs no locks.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use stapes_audio_win::AudioSession;
use stapes_core::{Effect, Session, SessionId};
use stapes_store::Store;

use crate::events::{EngineEvent, Opened};
use crate::knowledge::{GameIdentity, Knowledge};
use crate::measure::Measurement;

/// How often timed phases (the gain ramp) advance.
const TICK: Duration = Duration::from_millis(66);
/// How often closed sessions are swept.
const SWEEP_EVERY: Duration = Duration::from_secs(1);

/// One session the engine manages.
struct Tracked {
    audio: AudioSession,
    session: Session,
    identity: GameIdentity,
    executable: String,
    measurement: Option<Measurement>,
}

/// Owns every managed session until the engine shuts down.
pub(crate) struct Orchestrator {
    store: Store,
    knowledge: Arc<Mutex<Knowledge>>,
    events: Sender<EngineEvent>,
    epoch: Instant,
    tracked: HashMap<SessionId, Tracked>,
    last_sweep: Instant,
}

impl Orchestrator {
    pub(crate) fn new(
        store: Store,
        knowledge: Arc<Mutex<Knowledge>>,
        events: Sender<EngineEvent>,
        epoch: Instant,
    ) -> Self {
        Self {
            store,
            knowledge,
            events,
            epoch,
            tracked: HashMap::new(),
            last_sweep: Instant::now(),
        }
    }

    /// Processes events until [`EngineEvent::Shutdown`], then restores every volume.
    pub(crate) fn run(mut self, events: &Receiver<EngineEvent>) {
        loop {
            match events.recv_timeout(TICK) {
                Ok(EngineEvent::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(EngineEvent::Opened(opened)) => self.on_opened(*opened),
                Ok(EngineEvent::Measured { session, result }) => self.on_measured(session, result),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.shutdown();
    }

    fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    fn on_opened(&mut self, opened: Opened) {
        let Opened {
            audio,
            session,
            identity,
            executable,
            original,
            pending,
            latency,
        } = opened;
        if let Some(original) = original
            && let Err(error) = self.store.remember_original(&executable, original)
        {
            tracing::error!(%error, game = %identity.title, "could not record the original volume");
        }
        tracing::info!(
            game = %identity.title,
            gain = %session.gain(),
            latency_ms = latency.as_secs_f64() * 1000.0,
            known = session.loudness().is_some(),
            "game opened audio",
        );
        let id = session.id();
        let mut tracked = Tracked {
            audio,
            session,
            identity,
            executable,
            measurement: None,
        };
        for effect in pending {
            self.execute(&mut tracked, effect);
        }
        self.tracked.insert(id, tracked);
    }

    fn on_measured(&mut self, id: SessionId, result: Result<Option<stapes_core::Lufs>, String>) {
        let now = self.now();
        let Some(mut tracked) = self.tracked.remove(&id) else {
            return;
        };
        match result {
            Ok(Some(loudness)) => {
                tracing::info!(game = %tracked.identity.title, %loudness, "measured");
                for effect in tracked.session.on_measured(loudness, now) {
                    self.execute(&mut tracked, effect);
                }
            }
            Ok(None) => {
                tracked.measurement = None;
                tracing::info!(
                    game = %tracked.identity.title,
                    "no sound while measuring; staying behind the blind shield",
                );
            }
            Err(error) => {
                tracked.measurement = None;
                tracing::warn!(game = %tracked.identity.title, %error, "measurement failed");
            }
        }
        self.tracked.insert(id, tracked);
    }

    fn tick(&mut self) {
        let now = self.now();
        let ids: Vec<SessionId> = self.tracked.keys().copied().collect();
        for id in ids {
            if let Some(mut tracked) = self.tracked.remove(&id) {
                for effect in tracked.session.tick(now) {
                    self.execute(&mut tracked, effect);
                }
                self.tracked.insert(id, tracked);
            }
        }
        if self.last_sweep.elapsed() >= SWEEP_EVERY {
            self.last_sweep = Instant::now();
            self.sweep_closed();
        }
    }

    /// Forgets sessions whose game closed. Their journal entry stays: the game
    /// keeps Stapes' gain in the Windows mixer until Stapes restores it.
    fn sweep_closed(&mut self) {
        self.tracked.retain(|_, tracked| {
            let open = !tracked.audio.is_expired();
            if !open {
                if let Some(measurement) = &tracked.measurement {
                    measurement.stop();
                }
                tracing::info!(game = %tracked.identity.title, "game closed audio");
            }
            open
        });
    }

    fn execute(&self, tracked: &mut Tracked, effect: Effect) {
        match effect {
            Effect::SetGain(gain) => {
                if let Err(error) = tracked.audio.set_gain(gain) {
                    tracing::warn!(game = %tracked.identity.title, %error, "could not set the gain");
                } else {
                    tracing::debug!(game = %tracked.identity.title, %gain, "gain set");
                }
            }
            Effect::StartMeasuring => {
                tracing::info!(game = %tracked.identity.title, "unknown game: measuring behind the blind shield");
                tracked.measurement = Some(Measurement::start(
                    tracked.session.id(),
                    tracked.audio.process_id(),
                    tracked.session.gain(),
                    tracked.session.timing().measure_for,
                    self.events.clone(),
                ));
            }
            Effect::StopMeasuring => {
                if let Some(measurement) = tracked.measurement.take() {
                    measurement.stop();
                }
            }
            Effect::SaveProfile(profile) => {
                let game = tracked.session.game();
                if let Err(error) = self.store.save_measured(game, profile.loudness) {
                    tracing::error!(game = %tracked.identity.title, %error, "could not save the profile");
                }
                if let Ok(mut knowledge) = self.knowledge.lock() {
                    knowledge.record_measured(game, profile);
                }
            }
        }
    }

    /// Puts every managed game back to the volume it had before Stapes.
    fn shutdown(self) {
        let mut restored = 0_usize;
        for tracked in self.tracked.values() {
            if let Some(measurement) = &tracked.measurement {
                measurement.stop();
            }
            match self.store.original(&tracked.executable) {
                Ok(Some(original)) => {
                    if tracked.audio.set_amplitude(original).is_ok() {
                        let _ = self.store.forget_original(&tracked.executable);
                        restored += 1;
                    }
                }
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "could not read the volume journal"),
            }
        }
        tracing::info!(restored, "engine stopped; original volumes restored");
    }
}
