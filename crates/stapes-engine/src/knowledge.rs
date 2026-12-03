//! What the engine knows about games, kept in memory for the fast path.
//!
//! The session notification runs on a Windows thread and must decide the
//! volume within a fraction of a millisecond, so it never touches the
//! database. It reads this in-memory copy instead; the orchestrator keeps it
//! in sync with the store.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use stapes_core::{
    Adjustment, ExecutableName, GainPolicy, GameId, LoudnessProfile, SessionId, Timing,
};
use stapes_steam::Catalog;
use stapes_store::{GameProfiles, Store, StoreError};

use crate::ceiling::{Ceiling, LastVolume};

/// A recognized game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameIdentity {
    /// The game's stable id.
    pub(crate) game: GameId,
    /// The name to show and log.
    pub(crate) title: String,
}

/// The engine's in-memory view of games, profiles and settings.
pub(crate) struct Knowledge {
    catalog: Catalog,
    managed_executables: Vec<ExecutableName>,
    profiles: HashMap<GameId, GameProfiles>,
    adjustments: HashMap<GameId, Adjustment>,
    ignored: HashSet<GameId>,
    policy: GainPolicy,
    timing: Timing,
    next_session: u64,
    /// Open sessions, by Windows instance id → lowercase executable path.
    managed_sessions: HashMap<String, String>,
    /// Lowercase executable path → its mixer volume as Stapes last left it.
    volumes: HashMap<String, LastVolume>,
}

impl Knowledge {
    /// Loads everything the fast path needs from the store.
    pub(crate) fn load(
        store: &Store,
        catalog: Catalog,
        managed_executables: Vec<ExecutableName>,
        timing: Timing,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            catalog,
            managed_executables,
            profiles: store.all_profiles()?.into_iter().collect(),
            adjustments: store.all_adjustments()?.into_iter().collect(),
            ignored: store.ignored()?.into_iter().collect(),
            policy: crate::settings::policy(store)?,
            timing,
            next_session: 1,
            managed_sessions: HashMap::new(),
            volumes: store
                .journal()?
                .into_iter()
                .map(|entry| {
                    let last = LastVolume {
                        ceiling: Ceiling::new(entry.original),
                        applied: entry.applied,
                    };
                    (entry.executable, last)
                })
                .collect(),
        })
    }

    /// The game that owns an executable, if Stapes should manage it.
    ///
    /// Only Steam games and executables the player added are recognized:
    /// everything else (system services, overlays, launchers) is left alone.
    pub(crate) fn identify(&self, executable: &str) -> Option<GameIdentity> {
        if let Some(entry) = self.catalog.owner_of(Path::new(executable)) {
            return Some(GameIdentity {
                game: GameId::Steam(entry.app_id),
                title: entry.name.clone(),
            });
        }
        let name = ExecutableName::from_path(executable)?;
        self.managed_executables
            .contains(&name)
            .then(|| GameIdentity {
                title: name.as_str().to_owned(),
                game: GameId::Executable(name),
            })
    }

    /// Whether the player told Stapes to leave this game alone.
    pub(crate) fn is_ignored(&self, game: &GameId) -> bool {
        self.ignored.contains(game)
    }

    /// The profile to use for a game, if any.
    pub(crate) fn profile(&self, game: &GameId) -> Option<LoudnessProfile> {
        self.profiles.get(game).and_then(GameProfiles::preferred)
    }

    /// The player's fine tuning for a game.
    pub(crate) fn adjustment(&self, game: &GameId) -> Adjustment {
        self.adjustments
            .get(game)
            .copied()
            .unwrap_or(Adjustment::NONE)
    }

    /// The gain rules in effect.
    pub(crate) const fn policy(&self) -> GainPolicy {
        self.policy
    }

    /// The phase durations in effect.
    pub(crate) const fn timing(&self) -> Timing {
        self.timing
    }

    /// The installed Steam games.
    pub(crate) fn installed(&self) -> &[stapes_steam::CatalogEntry] {
        self.catalog.entries()
    }

    /// Hands out a fresh session id.
    pub(crate) fn next_session_id(&mut self) -> SessionId {
        let id = SessionId::new(self.next_session);
        self.next_session += 1;
        id
    }

    /// Claims a session (by its Windows instance id) for management. Returns `false` if it
    /// is already managed, so a session reported twice (after a device rescan, for example)
    /// is not started over.
    pub(crate) fn claim_session(&mut self, instance: &str, executable: &str) -> bool {
        if self.managed_sessions.contains_key(instance) {
            return false;
        }
        self.managed_sessions
            .insert(instance.to_owned(), executable.to_lowercase());
        true
    }

    /// Releases a session that closed.
    pub(crate) fn release_session(&mut self, instance: &str) {
        self.managed_sessions.remove(instance);
    }

    /// The player's own mixer volume for a game that just opened a session showing `current`.
    ///
    /// While another session of the same game is open, what Windows shows on a new one may be
    /// an older volume of Stapes' own, so the one already known wins.
    pub(crate) fn ceiling(&self, executable: &str, current: Option<f32>) -> Ceiling {
        let key = executable.to_lowercase();
        let last = self.volumes.get(&key).copied();
        let already_open = self.managed_sessions.values().any(|open| *open == key);
        match last {
            Some(last) if already_open => last.ceiling,
            _ => Ceiling::when_opening(current, last),
        }
    }

    /// Remembers a game's mixer volume after Stapes changed it.
    pub(crate) fn remember_volume(&mut self, executable: &str, ceiling: Ceiling, applied: f32) {
        let last = LastVolume {
            ceiling,
            applied: Some(applied),
        };
        self.volumes.insert(executable.to_lowercase(), last);
    }

    /// Records the player's new fine tuning for a game.
    pub(crate) fn set_adjustment(&mut self, game: &GameId, adjustment: Adjustment) {
        if adjustment == Adjustment::NONE {
            self.adjustments.remove(game);
        } else {
            self.adjustments.insert(game.clone(), adjustment);
        }
    }

    /// Replaces the gain rules (the player changed the reference).
    pub(crate) fn set_policy(&mut self, policy: GainPolicy) {
        self.policy = policy;
    }

    /// Records a profile measured on this computer.
    pub(crate) fn record_measured(&mut self, game: &GameId, profile: LoudnessProfile) {
        self.profiles.entry(game.clone()).or_default().measured = Some(profile);
    }

    /// Forgets the measurement made on this computer: the game is measured again next time.
    pub(crate) fn forget_measured(&mut self, game: &GameId) {
        if let Some(profiles) = self.profiles.get_mut(game) {
            profiles.measured = None;
        }
    }

    /// Marks or unmarks a game as one Stapes leaves alone.
    pub(crate) fn set_ignored(&mut self, game: &GameId, ignored: bool) {
        if ignored {
            self.ignored.insert(game.clone());
        } else {
            self.ignored.remove(game);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use stapes_core::{Lufs, SteamAppId};
    use stapes_steam::{AppManifest, LibraryFolder};

    use super::*;

    fn knowledge() -> Knowledge {
        let store = Store::open_in_memory().unwrap();
        store
            .save_community(&GameId::Steam(SteamAppId::new(730)), Lufs::new(-16.0), 9870)
            .unwrap();
        let libraries = vec![LibraryFolder {
            path: PathBuf::from(r"D:\SteamLibrary"),
            apps: vec![SteamAppId::new(730)],
        }];
        let manifests = vec![AppManifest {
            app_id: SteamAppId::new(730),
            name: "Counter-Strike 2".into(),
            install_dir: "Counter-Strike Global Offensive".into(),
        }];
        let managed = vec![ExecutableName::from_path("MyGame.exe").unwrap()];
        Knowledge::load(
            &store,
            Catalog::new(&libraries, &manifests),
            managed,
            Timing::default(),
        )
        .unwrap()
    }

    #[test]
    fn recognizes_steam_games_by_folder() {
        let identity = knowledge()
            .identify(r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe")
            .unwrap();
        assert_eq!(identity.game, GameId::Steam(SteamAppId::new(730)));
        assert_eq!(identity.title, "Counter-Strike 2");
    }

    const GAME: &str = r"C:\Games\MyGame\MyGame.exe";

    #[test]
    fn the_journal_survives_a_restart() {
        let store = Store::open_in_memory().unwrap();
        store.record_volume(GAME, 0.6, 0.15).unwrap();
        let knowledge =
            Knowledge::load(&store, Catalog::default(), Vec::new(), Timing::default()).unwrap();
        // The mixer still shows what Stapes set before it was killed.
        assert_eq!(
            knowledge.ceiling(&GAME.to_uppercase(), Some(0.15)),
            Ceiling::new(0.6)
        );
        assert_eq!(knowledge.ceiling(r"C:\b.exe", None), Ceiling::FULL);
    }

    #[test]
    fn a_second_session_of_an_open_game_shares_its_ceiling() {
        let mut knowledge = knowledge();
        knowledge.remember_volume(GAME, Ceiling::FULL, 0.8);
        // An older volume of Stapes' own: alone, it would look like the player's choice.
        assert_eq!(knowledge.ceiling(GAME, Some(0.25)), Ceiling::new(0.25));
        assert!(knowledge.claim_session("first", GAME));
        assert_eq!(knowledge.ceiling(GAME, Some(0.25)), Ceiling::FULL);
    }

    #[test]
    fn recognizes_executables_the_player_added() {
        let identity = knowledge().identify(r"C:\Games\MyGame\MyGame.exe").unwrap();
        assert_eq!(identity.title, "mygame.exe");
    }

    #[test]
    fn leaves_everything_else_alone() {
        let knowledge = knowledge();
        assert!(
            knowledge
                .identify(r"C:\Windows\System32\svchost.exe")
                .is_none()
        );
        assert!(
            knowledge
                .identify(r"C:\Users\x\AppData\Local\Discord\discordhookhelper64.exe")
                .is_none()
        );
    }

    #[test]
    fn serves_profiles_loaded_from_the_store() {
        let mut knowledge = knowledge();
        let cs2 = GameId::Steam(SteamAppId::new(730));
        assert!(
            knowledge
                .profile(&cs2)
                .is_some_and(|p| (p.loudness.get() - -16.0).abs() < 1e-4)
        );
        knowledge.record_measured(&cs2, LoudnessProfile::measured(Lufs::new(-14.0)));
        assert!(
            knowledge
                .profile(&cs2)
                .is_some_and(|p| (p.loudness.get() - -14.0).abs() < 1e-4)
        );
    }

    #[test]
    fn a_session_is_claimed_once_until_released() {
        let mut knowledge = knowledge();
        assert!(knowledge.claim_session("session-a", GAME));
        assert!(!knowledge.claim_session("session-a", GAME));
        assert!(knowledge.claim_session("session-b", GAME));
        knowledge.release_session("session-a");
        assert!(knowledge.claim_session("session-a", GAME));
    }

    #[test]
    fn session_ids_are_unique() {
        let mut knowledge = knowledge();
        assert_ne!(knowledge.next_session_id(), knowledge.next_session_id());
    }
}
