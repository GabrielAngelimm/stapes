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

use crate::ceiling::Ceiling;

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
    managed_sessions: HashSet<String>,
    /// Lowercase executable path → the mixer volume it had before Stapes first touched it.
    originals: HashMap<String, f32>,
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
            policy: GainPolicy::new(store.reference()?),
            timing,
            next_session: 1,
            managed_sessions: HashSet::new(),
            originals: store
                .journal()?
                .into_iter()
                .map(|entry| (entry.executable.to_lowercase(), entry.original))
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

    /// How many Steam games the catalog knows.
    pub(crate) fn catalog_size(&self) -> usize {
        self.catalog.entries().len()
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
    pub(crate) fn claim_session(&mut self, instance: &str) -> bool {
        self.managed_sessions.insert(instance.to_owned())
    }

    /// Releases a session that closed.
    pub(crate) fn release_session(&mut self, instance: &str) {
        self.managed_sessions.remove(instance);
    }

    /// The player's own mixer volume for `executable`, which Stapes never goes above.
    ///
    /// Windows keeps the volume Stapes set after a game closes, so the mixer's
    /// `current` volume only counts the first time Stapes sees the game; after
    /// that the volume recorded then wins.
    pub(crate) fn ceiling(&mut self, executable: &str, current: Option<f32>) -> Ceiling {
        let key = executable.to_lowercase();
        if let Some(&original) = self.originals.get(&key) {
            return Ceiling::new(original);
        }
        match current {
            Some(volume) => {
                self.originals.insert(key, volume);
                Ceiling::new(volume)
            }
            None => Ceiling::FULL,
        }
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

    #[test]
    fn the_first_volume_seen_is_the_ceiling() {
        let mut knowledge = knowledge();
        let game = r"C:\Games\MyGame\MyGame.exe";
        assert_eq!(knowledge.ceiling(game, Some(0.5)), Ceiling::new(0.5));
        // Later the mixer shows what Stapes set; the player's volume still wins.
        assert_eq!(
            knowledge.ceiling(&game.to_uppercase(), Some(0.25)),
            Ceiling::new(0.5)
        );
    }

    #[test]
    fn the_journal_survives_a_restart() {
        let store = Store::open_in_memory().unwrap();
        store.remember_original(r"C:\Games\a.exe", 0.6).unwrap();
        let mut knowledge =
            Knowledge::load(&store, Catalog::default(), Vec::new(), Timing::default()).unwrap();
        assert_eq!(
            knowledge.ceiling(r"C:\Games\a.exe", Some(0.3)),
            Ceiling::new(0.6)
        );
        assert_eq!(knowledge.ceiling(r"C:\Games\b.exe", None), Ceiling::FULL);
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
        assert!(knowledge.claim_session("session-a"));
        assert!(!knowledge.claim_session("session-a"));
        assert!(knowledge.claim_session("session-b"));
        knowledge.release_session("session-a");
        assert!(knowledge.claim_session("session-a"));
    }

    #[test]
    fn session_ids_are_unique() {
        let mut knowledge = knowledge();
        assert_ne!(knowledge.next_session_id(), knowledge.next_session_id());
    }
}
