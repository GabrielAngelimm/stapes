//! The time-critical path: runs on the Windows notification thread the instant
//! a session opens, and must set the volume before the game's first sound.
//!
//! It only reads memory, applies the first gain and hands the rest to the
//! orchestrator. The one exception is a game installed after Stapes read the
//! library: its manifest is looked up right there, because it has to be protected too.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use stapes_audio_win::{AudioError, AudioSession};
use stapes_core::{SteamAppId, Volume};
use stapes_win::process;

use crate::audio::GameAudio;
use crate::events::{EngineEvent, LeftAlone, Opened};
use crate::knowledge::{Decision, GameIdentity, Opening, SharedKnowledge};
use crate::steam::installed_game_at;

/// Asks Steam which game is open.
pub(crate) type RunningGame = fn() -> Option<SteamAppId>;

/// Meets every session as it opens.
#[derive(Clone)]
pub(crate) struct FastPath {
    knowledge: SharedKnowledge,
    events: Sender<EngineEvent>,
    /// `None` not to recognize the games of the Steam library.
    running_game: Option<RunningGame>,
}

impl FastPath {
    pub(crate) const fn new(
        knowledge: SharedKnowledge,
        events: Sender<EngineEvent>,
        running_game: Option<RunningGame>,
    ) -> Self {
        Self {
            knowledge,
            events,
            running_game,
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
        let program = audio.process_id();
        // Stapes shows up too, when it hears a game.
        if program == 0 || program == std::process::id() || audio.is_system_sounds() {
            return;
        }
        let Some(executable) = process::executable_path(program) else {
            tracing::debug!(process = program, "cannot tell who opened audio");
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
            Decision::CarryOn => return,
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

    /// The game a program belongs to, even one installed after the library was read.
    fn identify(&self, executable: &str, fresh: bool) -> Option<GameIdentity> {
        let Some(running_game) = self.running_game else {
            return self.knowledge.lock().identify(executable, || None);
        };
        let known = self.knowledge.lock().identify(executable, running_game);
        if known.is_some() {
            return known;
        }
        let installed_since = installed_game_at(Path::new(executable));
        let is_library_old = installed_since.is_some();
        let identity = installed_since.and_then(|game| {
            let mut knowledge = self.knowledge.lock();
            knowledge.add_game(game);
            knowledge.identify(executable, running_game)
        });
        // Only for what just opened. Each time the library changes the open sessions are looked
        // at again, so one that it never explains would have it read without end.
        if fresh && (is_library_old || self.has_to_look_for(running_game())) {
            let _ = self.events.send(EngineEvent::LibraryChanged);
        }
        identity
    }

    /// Whether the game that is running may be a new one that runs from outside the library.
    /// Then it takes knowing its executables, which takes longer: it is picked up as soon as
    /// they are read.
    fn has_to_look_for(&self, running: Option<SteamAppId>) -> bool {
        running.is_some_and(|game| self.knowledge.lock().has_to_look_for(game))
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

    const HADES: SteamAppId = SteamAppId::new(1_145_360);

    fn fast_path(catalog: Catalog, running: RunningGame) -> (FastPath, Receiver<EngineEvent>) {
        let store = Store::open_in_memory().unwrap();
        let knowledge = Knowledge::load(&store, catalog, Vec::new(), Timing::default()).unwrap();
        let (events, received) = mpsc::channel();
        let path = FastPath::new(SharedKnowledge::new(knowledge), events, Some(running));
        (path, received)
    }

    #[test]
    fn a_game_installed_while_stapes_runs_is_protected_at_once() {
        let folder = TempDir::new("fast-path");
        let steam = steam_in(&folder);
        let (fast_path, events) = fast_path(steam.catalog().unwrap(), || None);
        let hades = install(&folder, HADES, "Hades");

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
    fn a_game_the_library_never_shows_does_not_have_it_read_again_and_again() {
        let folder = TempDir::new("fast-path-unlisted");
        steam_in(&folder);
        let hades = install(&folder, HADES, "Hades");
        let (fast_path, events) = fast_path(Catalog::default(), || None);
        // Looked at again, as after each time the library is read.
        let audio = FakeAudio::new("hades", 1.0);
        fast_path.on_program(audio, hades.to_str().unwrap(), Instant::now(), false);
        assert!(matches!(events.recv(), Ok(EngineEvent::Opened(_))));
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn a_game_that_runs_from_elsewhere_has_its_executables_read_if_they_were_not() {
        let folder = TempDir::new("fast-path-elsewhere");
        let steam = steam_in(&folder);
        install(&folder, HADES, "Hades");
        let elsewhere = r"C:\Users\player\AppData\Local\Hades.exe";
        let opens = |catalog, running| {
            let (fast_path, events) = fast_path(catalog, running);
            let audio = FakeAudio::new("hades", 1.0);
            fast_path.on_program(audio, elsewhere, Instant::now(), true);
            events.try_recv().ok()
        };
        let quick = steam.catalog().unwrap();
        let changed = opens(quick.clone(), || Some(HADES));
        assert!(matches!(changed, Some(EngineEvent::LibraryChanged)));
        assert!(opens(quick.clone(), || None).is_none());
        let full = steam.full_catalog(&quick).unwrap();
        let opened = opens(full, || Some(HADES));
        assert!(matches!(opened, Some(EngineEvent::Opened(_))));
    }

    #[test]
    fn a_game_nobody_can_tell_does_not_have_the_library_read_at_every_sound() {
        let (fast_path, events) = fast_path(Catalog::default(), || Some(HADES));
        let browser = r"C:\Program Files\Browser\browser.exe";
        let notification = |fresh| {
            let audio = FakeAudio::new("browser", 1.0);
            fast_path.on_program(audio, browser, Instant::now(), fresh);
            events.try_recv().ok()
        };
        assert!(notification(false).is_none());
        assert!(matches!(
            notification(true),
            Some(EngineEvent::LibraryChanged)
        ));
        assert!(notification(true).is_none());
    }

    #[test]
    fn other_programs_are_not_touched() {
        let (fast_path, events) = fast_path(Catalog::default(), || None);
        let audio = FakeAudio::new("browser", 0.8);
        let browser = r"C:\Program Files\Browser\browser.exe";
        fast_path.on_program(audio.clone(), browser, Instant::now(), false);
        assert!((audio.slider() - 0.8).abs() < f32::EPSILON);
        assert!(events.try_recv().is_err());
    }
}
