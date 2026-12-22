//! What the engine knows about games, kept in memory for the fast path.
//!
//! The session notification runs on a Windows thread and must decide the
//! volume within a fraction of a millisecond, so it never touches the
//! database. It reads this in-memory copy instead; the orchestrator keeps it
//! in sync with the store.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use stapes_core::{
    Adjustment, Decibels, ExecutableName, GainPolicy, GameId, Lufs, Session, SessionId, SteamAppId,
    Timing, Volume,
};
use stapes_steam::{Catalog, InstalledGame};
use stapes_store::{Store, StoreError};

use crate::ceiling::{self, LastVolume};
use crate::settings;

/// What the engine knows, shared by the fast path and the orchestrator.
#[derive(Clone)]
pub(crate) struct SharedKnowledge(Arc<Mutex<Knowledge>>);

impl SharedKnowledge {
    pub(crate) fn new(knowledge: Knowledge) -> Self {
        Self(Arc::new(Mutex::new(knowledge)))
    }

    /// Takes hold of it until the guard is dropped. A game may be opening right then, so it is
    /// never held while reading a file or the database.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Knowledge> {
        // Nothing leaves it half changed, so it is still good after a panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The game a program belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameIdentity {
    /// The game's stable id.
    pub(crate) game: GameId,
    /// The name to show and log.
    pub(crate) title: String,
    /// Whether the program only comes with the game, like a launcher, as far as its name tells.
    pub(crate) is_helper: bool,
}

/// A session that just opened.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opening<'a> {
    /// Identifies it among the open ones.
    pub(crate) instance: &'a str,
    /// Names the volume Windows keeps for it.
    pub(crate) volume: &'a str,
    /// The full path of its program.
    pub(crate) executable: &'a str,
    /// Where its slider is in the mixer, if Windows said.
    pub(crate) shown: Option<Volume>,
}

/// What to do about a session that just opened.
#[derive(Debug, PartialEq)]
pub(crate) enum Decision {
    /// Play it at the session's gain, under the player's own volume.
    Protect {
        /// The session, already started.
        session: Session,
        /// The player's own volume for it.
        ceiling: Volume,
    },
    /// The player wants it left alone.
    LeaveAlone {
        /// Its own volume, if the mixer or the journal still has one Stapes left behind.
        give_back: Option<Volume>,
    },
    /// Nothing: it is managed already.
    CarryOn,
}

/// The engine's in-memory view of games, readings and settings.
pub(crate) struct Knowledge {
    catalog: Catalog,
    /// The running game the library was last read again for.
    looked_for: Option<SteamAppId>,
    managed_executables: Vec<ExecutableName>,
    readings: HashMap<GameId, Lufs>,
    adjustments: HashMap<GameId, Adjustment>,
    ignored: HashSet<GameId>,
    not_games: HashSet<GameId>,
    policy: GainPolicy,
    timing: Timing,
    next_session: u64,
    /// The managed sessions: the instance of each, and which volume Windows keeps for it.
    open_sessions: HashMap<String, String>,
    /// Each volume Windows keeps, as Stapes last left it. Entries from before Stapes told a
    /// game's sessions apart are under the executable's lowercase path.
    volumes: HashMap<String, LastVolume>,
}

impl Knowledge {
    /// Loads everything the fast path needs from the store.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub(crate) fn load(
        store: &Store,
        catalog: Catalog,
        managed_executables: Vec<ExecutableName>,
        timing: Timing,
    ) -> Result<Self, StoreError> {
        let volumes = store.journal()?.into_iter().map(|entry| {
            let last = LastVolume {
                ceiling: entry.original,
                applied: entry.applied,
            };
            (entry.volume, last)
        });
        Ok(Self {
            catalog,
            looked_for: None,
            managed_executables,
            readings: store.readings()?.into_iter().collect(),
            adjustments: store.adjustments()?.into_iter().collect(),
            ignored: store.ignored()?.into_iter().collect(),
            not_games: store.not_games()?.into_iter().collect(),
            policy: settings::policy(store)?,
            timing,
            next_session: 1,
            open_sessions: HashMap::new(),
            volumes: volumes.collect(),
        })
    }

    /// The game a program belongs to, if Stapes should manage it. `running` tells which game
    /// Steam says is open, and is only asked when the program could be of more than one.
    ///
    /// Only the Steam library and the executables given on the command line are recognized:
    /// everything else, like a browser or a system service, is left alone.
    pub(crate) fn identify(
        &self,
        executable: &str,
        running: impl FnOnce() -> Option<SteamAppId>,
    ) -> Option<GameIdentity> {
        let name = ExecutableName::from_path(executable)?;
        if let Some(owner) = self.catalog.owner_of(Path::new(executable), running) {
            return Some(GameIdentity {
                game: GameId::Steam(owner.app_id),
                title: owner.name.clone(),
                is_helper: owner.is_helper(name.as_str()),
            });
        }
        self.managed_executables
            .contains(&name)
            .then(|| GameIdentity {
                title: name.as_str().to_owned(),
                game: GameId::Executable(name),
                is_helper: false,
            })
    }

    /// Decides what to do about a session of `game` that just opened, and takes note of it.
    /// The first gain has to be applied right after this.
    pub(crate) fn open(&mut self, game: &GameId, opening: Opening<'_>) -> Decision {
        if self.open_sessions.contains_key(opening.instance) {
            // Reported again, after a change of outputs for example.
            return Decision::CarryOn;
        }
        let ceiling = self.ceiling(opening);
        if self.is_left_alone(game) {
            let is_out_of_place = opening.shown.is_some_and(|now| !now.is_same_as(ceiling));
            // It may be back already, and that has to be written down too. Otherwise, if the
            // player puts the slider where Stapes had it, it is taken for Stapes' doing.
            let last = self.volumes.get(opening.volume);
            let gives_back = is_out_of_place || last.is_some_and(LastVolume::is_turned_down);
            if gives_back {
                self.remember_volume(opening.volume, ceiling, ceiling);
            }
            return Decision::LeaveAlone {
                give_back: gives_back.then_some(ceiling),
            };
        }
        self.open_sessions
            .insert(opening.instance.to_owned(), opening.volume.to_owned());
        let session = Session::start(
            SessionId::new(self.next_session),
            game.clone(),
            self.loudness(game),
            self.adjustment(game),
            self.policy,
            self.timing,
        );
        self.next_session += 1;
        self.remember_volume(opening.volume, ceiling, ceiling.with_gain(session.gain()));
        Decision::Protect { session, ceiling }
    }

    /// The player's own mixer volume for a session that just opened.
    fn ceiling(&self, opening: Opening<'_>) -> Volume {
        let last = self
            .volumes
            .get(opening.volume)
            .or_else(|| self.volumes.get(&opening.executable.to_lowercase()))
            .copied();
        // While another session with the same volume is open, what Windows shows on a new one
        // may be an older volume of Stapes' own.
        let is_shared = self.open_sessions.values().any(|v| v == opening.volume);
        match last {
            Some(last) if is_shared => last.ceiling,
            _ => ceiling::when_opening(opening.shown, last),
        }
    }

    /// Stops managing a session, which may be reported again later.
    pub(crate) fn close(&mut self, instance: &str) {
        self.open_sessions.remove(instance);
    }

    /// Whether Stapes never touches this: the player said so, or said it is not a game.
    pub(crate) fn is_left_alone(&self, game: &GameId) -> bool {
        self.is_ignored(game) || !self.is_game(game)
    }

    /// Whether the player told Stapes never to turn this game down.
    pub(crate) fn is_ignored(&self, game: &GameId) -> bool {
        self.ignored.contains(game)
    }

    /// Whether this is a game at all: the player can say a program from the library is not.
    pub(crate) fn is_game(&self, game: &GameId) -> bool {
        !self.not_games.contains(game)
    }

    /// How loud a game is, if it was measured.
    pub(crate) fn loudness(&self, game: &GameId) -> Option<Lufs> {
        self.readings.get(game).copied()
    }

    /// The player's fine tuning for a game.
    pub(crate) fn adjustment(&self, game: &GameId) -> Adjustment {
        self.adjustments.get(game).copied().unwrap_or_default()
    }

    /// The gain Stapes plays a game at: none at all for one that is left alone. `None` for a
    /// game never measured, which only gets the blind shield until it is.
    pub(crate) fn gain(&self, game: &GameId) -> Option<Decibels> {
        let loudness = self.loudness(game)?;
        Some(if self.is_left_alone(game) {
            Decibels::ZERO
        } else {
            self.policy.gain_for(loudness, self.adjustment(game))
        })
    }

    /// The gain rules in effect.
    pub(crate) const fn policy(&self) -> GainPolicy {
        self.policy
    }

    /// The installed Steam games.
    pub(crate) const fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Replaces the installed Steam games. Returns whether anything changed.
    pub(crate) fn set_catalog(&mut self, catalog: Catalog) -> bool {
        let changed = self.catalog != catalog;
        self.catalog = catalog;
        changed
    }

    /// Whether the library has to be read again for the game Steam says is running: nothing is
    /// known of its executables. Once is enough, or a game nobody can tell by them would have the
    /// library read at every sound of any program.
    pub(crate) fn has_to_look_for(&mut self, running: SteamAppId) -> bool {
        let game = self.catalog.get(running);
        let is_known = game.is_some_and(|game| !game.executables().is_empty());
        !is_known && self.looked_for.replace(running) != Some(running)
    }

    /// Adds a game installed after the library was read.
    pub(crate) fn add_game(&mut self, game: InstalledGame) {
        self.catalog.add(game);
    }

    /// Remembers one of the volumes Windows keeps, after it changed.
    pub(crate) fn remember_volume(&mut self, volume: &str, ceiling: Volume, applied: Volume) {
        let last = LastVolume {
            ceiling,
            applied: Some(applied),
        };
        self.volumes.insert(volume.to_owned(), last);
    }

    pub(crate) fn set_reading(&mut self, game: &GameId, loudness: Lufs) {
        self.readings.insert(game.clone(), loudness);
    }

    /// Forgets how loud a game is, so it is measured again the next time it opens.
    pub(crate) fn forget_reading(&mut self, game: &GameId) {
        self.readings.remove(game);
    }

    pub(crate) fn set_adjustment(&mut self, game: &GameId, adjustment: Adjustment) {
        self.adjustments.insert(game.clone(), adjustment);
    }

    pub(crate) const fn set_policy(&mut self, policy: GainPolicy) {
        self.policy = policy;
    }

    pub(crate) fn set_ignored(&mut self, game: &GameId, ignored: bool) {
        list(&mut self.ignored, game, ignored);
    }

    pub(crate) fn set_is_game(&mut self, game: &GameId, is_game: bool) {
        list(&mut self.not_games, game, !is_game);
    }
}

fn list(games: &mut HashSet<GameId>, game: &GameId, listed: bool) {
    if listed {
        games.insert(game.clone());
    } else {
        games.remove(game);
    }
}

#[cfg(test)]
mod tests {
    use stapes_steam::AppManifest;

    use super::*;

    const CS2: SteamAppId = SteamAppId::new(730);
    const CS2_FOLDER: &str = r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive";
    const MY_GAME: &str = r"C:\Games\MyGame\MyGame.exe";

    fn my_game() -> GameId {
        GameId::Executable(ExecutableName::from_path(MY_GAME).unwrap())
    }

    fn knowledge_of(store: &Store) -> Knowledge {
        let manifest = AppManifest {
            app_id: CS2,
            name: "Counter-Strike 2".into(),
            install_dir: "Counter-Strike Global Offensive".into(),
            size_on_disk: 0,
        };
        let cs2 = InstalledGame::new(Path::new(r"D:\SteamLibrary"), manifest);
        let managed = vec![ExecutableName::from_path(MY_GAME).unwrap()];
        Knowledge::load(store, Catalog::new(cs2), managed, Timing::default()).unwrap()
    }

    fn knowledge() -> Knowledge {
        knowledge_of(&Store::open_in_memory().unwrap())
    }

    /// The first session of [`MY_GAME`], whose volume shows `shown`.
    fn opening(volume: &str, shown: f32) -> Opening<'_> {
        Opening {
            instance: "first",
            volume,
            executable: MY_GAME,
            shown: Some(Volume::new(shown)),
        }
    }

    /// The player's own volume for a session Stapes decided to protect.
    fn ceiling(decision: &Decision) -> f32 {
        match decision {
            Decision::Protect { ceiling, .. } => ceiling.get(),
            other => panic!("not protected: {other:?}"),
        }
    }

    fn identify(knowledge: &Knowledge, executable: &str) -> Option<GameIdentity> {
        knowledge.identify(executable, || None)
    }

    #[test]
    fn recognizes_steam_games_by_folder() {
        let knowledge = knowledge();
        let game = identify(&knowledge, &format!(r"{CS2_FOLDER}\game\bin\win64\cs2.exe"));
        let game = game.unwrap();
        assert_eq!(game.game, GameId::Steam(CS2));
        assert_eq!(game.title, "Counter-Strike 2");
        assert!(!game.is_helper);

        let helper = identify(&knowledge, &format!(r"{CS2_FOLDER}\CrashReporter.exe"));
        assert!(helper.unwrap().is_helper);
    }

    #[test]
    fn recognizes_what_the_command_line_asks_for_and_nothing_else() {
        let knowledge = knowledge();
        assert_eq!(identify(&knowledge, MY_GAME).unwrap().title, "mygame.exe");
        for other in [
            r"C:\Windows\System32\svchost.exe",
            r"C:\Users\x\AppData\Local\Discord\discordhookhelper64.exe",
        ] {
            assert_eq!(identify(&knowledge, other), None);
        }
    }

    #[test]
    fn a_game_never_heard_opens_behind_the_blind_shield() {
        let mut knowledge = knowledge();
        let Decision::Protect { session, ceiling } =
            knowledge.open(&my_game(), opening("game", 0.8))
        else {
            panic!("not protected");
        };
        assert_eq!(session.gain(), GainPolicy::DEFAULT_BLIND_SHIELD);
        assert_eq!(ceiling, Volume::new(0.8));
        assert_eq!(knowledge.gain(&my_game()), None);
    }

    #[test]
    fn a_game_stapes_knows_opens_at_its_gain() {
        let store = Store::open_in_memory().unwrap();
        store.save_reading(&my_game(), Lufs::new(-10.0)).unwrap();
        let mut knowledge = knowledge_of(&store);
        let Decision::Protect { session, .. } = knowledge.open(&my_game(), opening("game", 1.0))
        else {
            panic!("not protected");
        };
        assert_eq!(session.gain(), Decibels::new(-10.0));
        assert_eq!(knowledge.gain(&my_game()), Some(Decibels::new(-10.0)));

        knowledge.set_ignored(&my_game(), true);
        assert_eq!(knowledge.gain(&my_game()), Some(Decibels::ZERO));
    }

    #[test]
    fn a_session_reported_twice_is_opened_once() {
        let mut knowledge = knowledge();
        ceiling(&knowledge.open(&my_game(), opening("game", 1.0)));
        let again = opening("game", 0.25);
        assert_eq!(knowledge.open(&my_game(), again), Decision::CarryOn);
        knowledge.close("first");
        ceiling(&knowledge.open(&my_game(), again));
    }

    #[test]
    fn what_stapes_left_behind_is_not_taken_for_the_players_after_a_restart() {
        let store = Store::open_in_memory().unwrap();
        let record = |volume: &str| {
            let (original, applied) = (Volume::new(0.6), Volume::new(0.15));
            store.record_volume(volume, original, applied).unwrap();
        };
        record("game");
        // From before Stapes told a game's sessions apart.
        record(&MY_GAME.to_lowercase());
        for volume in ["game", "voice chat"] {
            let mut knowledge = knowledge_of(&store);
            let decision = knowledge.open(&my_game(), opening(volume, 0.15));
            assert!((ceiling(&decision) - 0.6).abs() < 1e-3);
        }
    }

    #[test]
    fn a_session_sharing_the_volume_of_an_open_one_shares_its_ceiling() {
        let mut knowledge = knowledge();
        ceiling(&knowledge.open(&my_game(), opening("game", 1.0)));
        // An older volume of Stapes' own: alone, it would look like the player's choice.
        let second = Opening {
            instance: "second",
            ..opening("game", 0.4)
        };
        assert!((ceiling(&knowledge.open(&my_game(), second)) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_game_left_alone_gets_back_the_volume_stapes_had_taken() {
        let mut knowledge = knowledge();
        knowledge.remember_volume("game", Volume::FULL, Volume::new(0.25));
        knowledge.set_is_game(&my_game(), false);
        let give_back = |knowledge: &mut Knowledge, shown| match knowledge
            .open(&my_game(), opening("game", shown))
        {
            Decision::LeaveAlone { give_back } => give_back,
            other => panic!("not left alone: {other:?}"),
        };
        assert_eq!(give_back(&mut knowledge, 0.25), Some(Volume::FULL));
        // From then on, whatever it shows is the player's.
        assert_eq!(give_back(&mut knowledge, 1.0), None);
        assert_eq!(give_back(&mut knowledge, 0.25), None);

        // Also if Windows kept what Stapes gave back when the game closed.
        knowledge.remember_volume("game", Volume::FULL, Volume::new(0.25));
        assert_eq!(give_back(&mut knowledge, 1.0), Some(Volume::FULL));
        assert_eq!(give_back(&mut knowledge, 0.25), None);
    }
}
