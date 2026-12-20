//! The time-critical path: runs on the Windows notification thread the instant
//! a session opens, and must set the volume before the game's first sound.
//!
//! It only reads memory, applies the first gain and hands the rest to the
//! orchestrator. The one exception is a game installed after Stapes read the
//! library: its manifest is read right there, because it has to be protected too.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use stapes_audio_win::{AudioError, AudioSession, executable_path};
use stapes_core::Volume;

use crate::audio::GameAudio;
use crate::events::{EngineEvent, LeftAlone, Opened};
use crate::knowledge::{Decision, GameIdentity, Opening, SharedKnowledge};
use crate::steam::{Steam, installed_game_at};

/// Meets every session as it opens.
#[derive(Clone)]
pub(crate) struct FastPath {
    knowledge: SharedKnowledge,
    events: Sender<EngineEvent>,
    /// Whether to recognize games of the Steam library.
    uses_steam: bool,
}

impl FastPath {
    pub(crate) const fn new(
        knowledge: SharedKnowledge,
        events: Sender<EngineEvent>,
        uses_steam: bool,
    ) -> Self {
        Self {
            knowledge,
            events,
            uses_steam,
        }
    }

    /// Handles a session Windows reported at `created_at`, just opened (`fresh`) or found open.
    pub(crate) fn on_session(
        &self,
        session: Result<AudioSession, AudioError>,
        created_at: Instant,
        fresh: bool,
    ) {
        let audio = match session {
            Ok(audio) => audio,
            Err(error) => {
                tracing::warn!(%error, "an audio session could not be read");
                return;
            }
        };
        if audio.process_id() == 0 || audio.is_system_sounds() {
            return;
        }
        let Some(executable) = executable_path(audio.process_id()) else {
            tracing::debug!(process = audio.process_id(), "cannot tell who opened audio");
            return;
        };
        self.on_program(Arc::new(audio), &executable, created_at, fresh);
    }

    /// Handles a session once the program it belongs to is known.
    pub(crate) fn on_program(
        &self,
        audio: Arc<dyn GameAudio>,
        executable: &str,
        created_at: Instant,
        fresh: bool,
    ) {
        if !fresh && audio.is_expired() {
            // Windows still lists it, but the game closed it.
            return;
        }
        let Some(identity) = self.identify(executable, fresh) else {
            return;
        };
        let opening = Opening {
            instance: audio.instance_id(),
            volume: audio.volume_id(),
            executable,
            shown: audio.volume().ok(),
        };
        let decision = self.knowledge.lock().open(&identity.game, opening);
        let event = match decision {
            Decision::Ignore => return,
            Decision::LeaveAlone { give_back } => {
                if let Some(volume) = give_back {
                    put(&*audio, volume, &identity);
                }
                EngineEvent::LeftAlone(LeftAlone {
                    volume: audio.volume_id().to_owned(),
                    identity,
                    given_back: give_back,
                })
            }
            Decision::Protect { session, ceiling } => {
                put(&*audio, ceiling.with_gain(session.gain()), &identity);
                EngineEvent::Opened(Box::new(Opened {
                    latency: created_at.elapsed(),
                    identity,
                    audio,
                    session,
                    ceiling,
                    fresh,
                }))
            }
        };
        let _ = self.events.send(event);
    }

    fn identify(&self, executable: &str, fresh: bool) -> Option<GameIdentity> {
        let known = self
            .knowledge
            .lock()
            .identify(executable, Steam::running_game);
        if known.is_some() || !self.uses_steam {
            return known;
        }
        if let Some(game) = installed_game_at(Path::new(executable)) {
            let mut knowledge = self.knowledge.lock();
            knowledge.add_game(game);
            let _ = self.events.send(EngineEvent::LibraryChanged);
            return knowledge.identify(executable, Steam::running_game);
        }
        // A new game may also run from outside the library. Then it takes knowing its
        // executables, which takes longer: it is picked up as soon as they are read.
        if fresh
            && let Some(running) = Steam::running_game()
            && self.knowledge.lock().catalog().get(running).is_none()
        {
            let _ = self.events.send(EngineEvent::LibraryChanged);
        }
        None
    }
}

fn put(audio: &dyn GameAudio, volume: Volume, identity: &GameIdentity) {
    if let Err(error) = audio.set_volume(volume) {
        tracing::warn!(game = %identity.title, %error, "could not apply the first volume");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use stapes_core::{SteamAppId, Timing};
    use stapes_steam::Catalog;
    use stapes_store::Store;

    use super::*;
    use crate::audio::fake::FakeAudio;
    use crate::knowledge::Knowledge;
    use crate::steam::tests::{install, steam_in};
    use crate::temp_dir::TempDir;

    fn fast_path(catalog: Catalog) -> (FastPath, Receiver<EngineEvent>) {
        let store = Store::open_in_memory().unwrap();
        let knowledge = Knowledge::load(&store, catalog, Vec::new(), Timing::default()).unwrap();
        let (events, received) = mpsc::channel();
        let path = FastPath::new(SharedKnowledge::new(knowledge), events, true);
        (path, received)
    }

    #[test]
    fn a_game_installed_while_stapes_runs_is_protected_at_once() {
        let folder = TempDir::new("fast-path");
        let steam = steam_in(&folder);
        let (fast_path, events) = fast_path(steam.catalog().unwrap());
        let hades = install(&folder, SteamAppId::new(1_145_360), "Hades");

        let audio = FakeAudio::new("hades", 1.0);
        fast_path.on_program(audio.clone(), hades.to_str().unwrap(), Instant::now(), true);
        assert!(audio.slider() < 0.3, "still at {}", audio.slider());
        assert!(matches!(events.recv(), Ok(EngineEvent::LibraryChanged)));
        let Ok(EngineEvent::Opened(opened)) = events.recv() else {
            panic!("not opened");
        };
        assert_eq!(opened.identity.title, "Hades");
    }

    #[test]
    fn other_programs_are_not_touched() {
        let (fast_path, events) = fast_path(Catalog::default());
        let audio = FakeAudio::new("browser", 0.8);
        let browser = r"C:\Program Files\Browser\browser.exe";
        fast_path.on_program(audio.clone(), browser, Instant::now(), false);
        assert!((audio.slider() - 0.8).abs() < f32::EPSILON);
        assert!(events.try_recv().is_err());
    }
}
