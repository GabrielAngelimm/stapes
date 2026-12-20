//! The local database: everything Stapes remembers between runs.
//!
//! One SQLite file in `%LOCALAPPDATA%\Stapes\stapes.db`, with versioned
//! migrations and WAL mode. It holds loudness profiles (measured here and
//! cached from the community), per-game fine tuning, ignored games, programs
//! that are not games, the preferences and the **volume journal**: the volume each game had before
//! Stapes changed it, so it can always be put back (ADR 0005 and 0010).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use stapes_core::{Adjustment, Decibels, GameId, LoudnessProfile, Lufs, Reference};

/// Schema migrations, applied in order. Index `n` upgrades from version `n` to `n + 1`.
const MIGRATIONS: &[&str] = &[
    r"
    CREATE TABLE profiles (
        game         TEXT    NOT NULL,
        source       TEXT    NOT NULL CHECK (source IN ('measured', 'community')),
        loudness     REAL    NOT NULL,
        measurements INTEGER,
        updated_at   INTEGER NOT NULL DEFAULT (unixepoch()),
        PRIMARY KEY (game, source)
    );
    CREATE TABLE adjustments (
        game TEXT PRIMARY KEY,
        db   REAL NOT NULL
    );
    CREATE TABLE ignored (
        game TEXT PRIMARY KEY
    );
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE volume_journal (
        executable TEXT    PRIMARY KEY,
        original   REAL    NOT NULL,
        changed_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
",
    r"
    CREATE TABLE seen (
        game      TEXT    PRIMARY KEY,
        title     TEXT    NOT NULL,
        gain      REAL    NOT NULL,
        last_seen INTEGER NOT NULL
    );
",
    // What Stapes last set in the mixer, to tell it from a volume the player chose (ADR 0010).
    // And the last session's gain goes away: the interface shows the next one.
    r"
    ALTER TABLE volume_journal ADD COLUMN applied REAL;
    ALTER TABLE seen DROP COLUMN gain;
",
    // Windows keeps one volume for each kind of session and output, not one for each game
    // (ADR 0011). Entries from before keep the executable's path.
    r"
    ALTER TABLE volume_journal RENAME COLUMN executable TO volume;
",
    // The two modes became one rule (ADR 0012). The reference meant something else under them
    // (a game could play 4 dB above it), so the player picks it again.
    r"
    DELETE FROM settings WHERE key IN ('mode', 'reference_lufs');
",
    // Steam also sells programs, and the player says which ones are not games (ADR 0012).
    r"
    CREATE TABLE not_games (
        game TEXT PRIMARY KEY
    );
",
];

/// Games the player told Stapes to leave alone.
const IGNORED: &str = "ignored";
/// Programs from the player's library that are not games.
const NOT_GAMES: &str = "not_games";

const REFERENCE_KEY: &str = "reference_lufs";

/// Why the database could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite reported an error.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The file was written by a newer version of Stapes.
    #[error(
        "database schema version {found} is newer than this version of Stapes understands ({known})"
    )]
    TooNew {
        /// Version found in the file.
        found: usize,
        /// Newest version this build knows.
        known: usize,
    },
}

/// The profiles known for one game.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GameProfiles {
    /// Measured on this computer.
    pub measured: Option<LoudnessProfile>,
    /// Cached from the community database.
    pub community: Option<LoudnessProfile>,
}

impl GameProfiles {
    /// The profile to use: a local measurement beats the community.
    #[must_use]
    pub fn preferred(&self) -> Option<LoudnessProfile> {
        LoudnessProfile::preferred(self.measured, self.community)
    }
}

/// A game Stapes managed recently, for the "Recentes" list.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenGame {
    /// The game.
    pub game: GameId,
    /// Its display name.
    pub title: String,
    /// When it was last seen, in Unix milliseconds.
    pub last_seen_ms: u64,
}

/// One of the volumes Windows keeps for games, as Stapes last left it.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalEntry {
    /// Which one: the name Windows gives it or, in entries from before Stapes recorded that,
    /// the full path of the executable. Lowercase.
    pub volume: String,
    /// The volume (0.0 to 1.0) the player had chosen.
    pub original: f32,
    /// The volume Stapes last set. `None` in entries written before Stapes recorded it.
    pub applied: Option<f32>,
}

/// The local database.
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens (or creates) the database file and brings its schema up to date.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be opened, or was written by a newer Stapes.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        Self::prepare(connection)
    }

    /// Opens a throwaway database in memory, for tests.
    ///
    /// # Errors
    ///
    /// Fails only if SQLite cannot allocate the database.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self, StoreError> {
        connection.busy_timeout(core::time::Duration::from_secs(2))?;
        let stored: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let version = usize::try_from(stored).unwrap_or(0);
        if version > MIGRATIONS.len() {
            return Err(StoreError::TooNew {
                found: version,
                known: MIGRATIONS.len(),
            });
        }
        let transaction = connection.transaction()?;
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            transaction.execute_batch(migration)?;
            let next = i64::try_from(index + 1).unwrap_or(i64::MAX);
            transaction.pragma_update(None, "user_version", next)?;
        }
        transaction.commit()?;
        Ok(Self { connection })
    }

    /// The profiles known for a game.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn profiles(&self, game: &GameId) -> Result<GameProfiles, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT source, loudness, measurements FROM profiles WHERE game = ?1",
        )?;
        let mut profiles = GameProfiles::default();
        let rows = statement.query_map([game.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, Option<u32>>(2)?,
            ))
        })?;
        for row in rows {
            let (source, loudness, measurements) = row?;
            let loudness = lufs(loudness);
            match source.as_str() {
                "measured" => profiles.measured = Some(LoudnessProfile::measured(loudness)),
                _ => {
                    profiles.community = Some(LoudnessProfile::community(
                        loudness,
                        measurements.unwrap_or(0),
                    ));
                }
            }
        }
        Ok(profiles)
    }

    /// Every game that has at least one profile, with its profiles.
    ///
    /// Rows with an unreadable game key are skipped.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn all_profiles(&self) -> Result<Vec<(GameId, GameProfiles)>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT DISTINCT game FROM profiles ORDER BY game")?;
        let keys: Vec<String> = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        keys.iter()
            .filter_map(|key| key.parse::<GameId>().ok())
            .map(|game| self.profiles(&game).map(|profiles| (game, profiles)))
            .collect()
    }

    /// Stores the loudness measured on this computer, replacing any previous one.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn save_measured(&self, game: &GameId, loudness: Lufs) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO profiles (game, source, loudness) VALUES (?1, 'measured', ?2)
             ON CONFLICT (game, source) DO UPDATE SET loudness = excluded.loudness, updated_at = unixepoch()",
            params![game.to_string(), f64::from(loudness.get())],
        )?;
        Ok(())
    }

    /// Forgets the loudness measured on this computer, so the game is measured again the
    /// next time it opens. A community profile, if any, stays.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn forget_measured(&self, game: &GameId) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM profiles WHERE game = ?1 AND source = 'measured'",
            [game.to_string()],
        )?;
        Ok(())
    }

    /// Caches a profile from the community database.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn save_community(
        &self,
        game: &GameId,
        loudness: Lufs,
        measurements: u32,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO profiles (game, source, loudness, measurements) VALUES (?1, 'community', ?2, ?3)
             ON CONFLICT (game, source) DO UPDATE SET
                 loudness = excluded.loudness, measurements = excluded.measurements, updated_at = unixepoch()",
            params![game.to_string(), f64::from(loudness.get()), measurements],
        )?;
        Ok(())
    }

    /// The player's fine tuning for a game ([`Adjustment::NONE`] if never set).
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn adjustment(&self, game: &GameId) -> Result<Adjustment, StoreError> {
        let db: Option<f64> = self
            .connection
            .query_row(
                "SELECT db FROM adjustments WHERE game = ?1",
                [game.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(db.map_or(Adjustment::NONE, |db| Adjustment::new(decibels(db))))
    }

    /// Every fine tuning the player set.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn all_adjustments(&self) -> Result<Vec<(GameId, Adjustment)>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT game, db FROM adjustments")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })?;
        let mut adjustments = Vec::new();
        for row in rows {
            let (key, db) = row?;
            if let Ok(game) = key.parse() {
                adjustments.push((game, Adjustment::new(decibels(db))));
            }
        }
        Ok(adjustments)
    }

    /// Stores the player's fine tuning for a game. [`Adjustment::NONE`] removes it.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_adjustment(&self, game: &GameId, adjustment: Adjustment) -> Result<(), StoreError> {
        if adjustment == Adjustment::NONE {
            self.connection.execute(
                "DELETE FROM adjustments WHERE game = ?1",
                [game.to_string()],
            )?;
        } else {
            self.connection.execute(
                "INSERT INTO adjustments (game, db) VALUES (?1, ?2)
                 ON CONFLICT (game) DO UPDATE SET db = excluded.db",
                params![game.to_string(), f64::from(adjustment.get().get())],
            )?;
        }
        Ok(())
    }

    /// Games the player told Stapes to leave alone.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn ignored(&self) -> Result<Vec<GameId>, StoreError> {
        self.games_in(IGNORED)
    }

    /// Marks or unmarks a game as ignored.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_ignored(&self, game: &GameId, ignored: bool) -> Result<(), StoreError> {
        self.set_listed(IGNORED, game, ignored)
    }

    /// Programs the player said are not games.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn not_games(&self) -> Result<Vec<GameId>, StoreError> {
        self.games_in(NOT_GAMES)
    }

    /// Records whether something in the player's library is a game.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_is_game(&self, game: &GameId, is_game: bool) -> Result<(), StoreError> {
        self.set_listed(NOT_GAMES, game, !is_game)
    }

    /// The games in one of the tables that only list games.
    fn games_in(&self, table: &str) -> Result<Vec<GameId>, StoreError> {
        let mut statement = self
            .connection
            .prepare(&format!("SELECT game FROM {table}"))?;
        let keys: Vec<String> = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(keys.iter().filter_map(|key| key.parse().ok()).collect())
    }

    /// Adds a game to one of those tables, or takes it out.
    fn set_listed(&self, table: &str, game: &GameId, listed: bool) -> Result<(), StoreError> {
        let sql = if listed {
            format!("INSERT OR IGNORE INTO {table} (game) VALUES (?1)")
        } else {
            format!("DELETE FROM {table} WHERE game = ?1")
        };
        self.connection.execute(&sql, [game.to_string()])?;
        Ok(())
    }

    /// The reference loudness, if the player picked one.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn reference(&self) -> Result<Option<Reference>, StoreError> {
        Ok(self
            .setting(REFERENCE_KEY)?
            .and_then(|value| value.parse::<f32>().ok())
            .map(|value| Reference::new(Lufs::new(value))))
    }

    /// Stores the reference loudness.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_reference(&self, reference: Reference) -> Result<(), StoreError> {
        self.set_setting(REFERENCE_KEY, &reference.get().get().to_string())
    }

    /// A preference stored as text, if the player ever set it.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    /// Stores a preference as text.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// A yes/no preference, or `default` if the player never changed it.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn flag(&self, key: &str, default: bool) -> Result<bool, StoreError> {
        Ok(self.setting(key)?.map_or(default, |value| value == "1"))
    }

    /// Stores a yes/no preference.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_flag(&self, key: &str, value: bool) -> Result<(), StoreError> {
        self.set_setting(key, if value { "1" } else { "0" })
    }

    /// Remembers that a game played just now.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn record_seen(&self, game: &GameId, title: &str, now_ms: u64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO seen (game, title, last_seen) VALUES (?1, ?2, ?3)
             ON CONFLICT (game) DO UPDATE SET
                 title = excluded.title, last_seen = excluded.last_seen",
            params![
                game.to_string(),
                title,
                i64::try_from(now_ms).unwrap_or(i64::MAX)
            ],
        )?;
        Ok(())
    }

    /// Every game seen, the most recent first.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn recent(&self) -> Result<Vec<SeenGame>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT game, title, last_seen FROM seen ORDER BY last_seen DESC")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        let mut games = Vec::new();
        for row in rows {
            let (key, title, last_seen) = row?;
            if let Ok(game) = key.parse() {
                games.push(SeenGame {
                    game,
                    title,
                    last_seen_ms: u64::try_from(last_seen).unwrap_or(0),
                });
            }
        }
        Ok(games)
    }

    /// Records, for one of the volumes Windows keeps, what it is without Stapes and what
    /// Stapes set.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn record_volume(
        &self,
        volume: &str,
        original: f32,
        applied: f32,
    ) -> Result<(), StoreError> {
        self.connection
            .prepare_cached(
                "INSERT INTO volume_journal (volume, original, applied) VALUES (?1, ?2, ?3)
                 ON CONFLICT (volume) DO UPDATE SET
                     original = excluded.original, applied = excluded.applied, changed_at = unixepoch()",
            )?
            .execute(params![
                volume,
                f64::from(original),
                f64::from(applied)
            ])?;
        Ok(())
    }

    /// Every volume Stapes ever changed.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn journal(&self) -> Result<Vec<JournalEntry>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT volume, original, applied FROM volume_journal ORDER BY volume")?;
        let rows = statement.query_map([], |row| {
            Ok(JournalEntry {
                volume: row.get(0)?,
                original: amplitude(row.get(1)?),
                applied: row.get::<_, Option<f64>>(2)?.map(amplitude),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

// SQLite stores REAL as f64; Stapes values (LUFS, dB, 0..1 volumes) are small and fit f32 exactly
// enough for audio.
#[allow(clippy::cast_possible_truncation)]
fn lufs(value: f64) -> Lufs {
    Lufs::new(value as f32)
}

#[allow(clippy::cast_possible_truncation)]
fn decibels(value: f64) -> Decibels {
    Decibels::new(value as f32)
}

#[allow(clippy::cast_possible_truncation)]
fn amplitude(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use stapes_core::{ExecutableName, SteamAppId};

    use super::*;

    fn store() -> Store {
        Store::open_in_memory().unwrap()
    }

    fn cs2() -> GameId {
        GameId::Steam(SteamAppId::new(730))
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_forgotten_measurement_leaves_the_community_profile() {
        let store = store();
        store.save_measured(&cs2(), Lufs::new(-14.0)).unwrap();
        store.save_community(&cs2(), Lufs::new(-16.0), 40).unwrap();
        store.forget_measured(&cs2()).unwrap();
        let profiles = store.profiles(&cs2()).unwrap();
        assert_eq!(profiles.measured, None);
        assert_eq!(
            profiles.community,
            Some(LoudnessProfile::community(Lufs::new(-16.0), 40))
        );
    }

    #[test]
    fn text_settings_are_stored_and_replaced() {
        let store = store();
        assert_eq!(store.setting("theme").unwrap(), None);
        store.set_setting("theme", "light").unwrap();
        store.set_setting("theme", "dark").unwrap();
        assert_eq!(store.setting("theme").unwrap().as_deref(), Some("dark"));
    }

    #[test]
    fn new_database_is_empty_with_defaults() {
        let store = store();
        assert_eq!(store.profiles(&cs2()).unwrap(), GameProfiles::default());
        assert_eq!(store.adjustment(&cs2()).unwrap(), Adjustment::NONE);
        assert_eq!(store.reference().unwrap(), None);
        assert!(store.journal().unwrap().is_empty());
    }

    #[test]
    fn local_measurement_and_community_profile_coexist() {
        let store = store();
        store
            .save_community(&cs2(), Lufs::new(-16.0), 9870)
            .unwrap();
        store.save_measured(&cs2(), Lufs::new(-15.2)).unwrap();
        let profiles = store.profiles(&cs2()).unwrap();
        assert_eq!(
            profiles.community,
            Some(LoudnessProfile::community(Lufs::new(-16.0), 9870))
        );
        assert!(
            profiles
                .preferred()
                .is_some_and(|p| close(p.loudness.get(), -15.2))
        );
    }

    #[test]
    fn measuring_again_replaces_the_old_reading() {
        let store = store();
        store.save_measured(&cs2(), Lufs::new(-15.2)).unwrap();
        store.save_measured(&cs2(), Lufs::new(-14.0)).unwrap();
        let measured = store.profiles(&cs2()).unwrap().measured.unwrap();
        assert!(close(measured.loudness.get(), -14.0));
    }

    #[test]
    fn all_profiles_lists_every_game() {
        let store = store();
        let hades = GameId::Executable(ExecutableName::from_path("Hades2.exe").unwrap());
        store.save_measured(&cs2(), Lufs::new(-15.2)).unwrap();
        store.save_community(&hades, Lufs::new(-22.5), 300).unwrap();
        let games: Vec<GameId> = store
            .all_profiles()
            .unwrap()
            .into_iter()
            .map(|(g, _)| g)
            .collect();
        assert_eq!(games.len(), 2);
        assert!(games.contains(&hades));
    }

    #[test]
    fn adjustments_are_stored_and_cleared() {
        let store = store();
        store
            .set_adjustment(&cs2(), Adjustment::new(Decibels::new(-1.5)))
            .unwrap();
        assert!(close(store.adjustment(&cs2()).unwrap().get().get(), -1.5));
        assert_eq!(store.all_adjustments().unwrap().len(), 1);
        store.set_adjustment(&cs2(), Adjustment::NONE).unwrap();
        assert!(store.all_adjustments().unwrap().is_empty());
    }

    #[test]
    fn ignored_games_toggle() {
        let store = store();
        store.set_ignored(&cs2(), true).unwrap();
        store.set_ignored(&cs2(), true).unwrap();
        assert_eq!(store.ignored().unwrap(), vec![cs2()]);
        store.set_ignored(&cs2(), false).unwrap();
        assert!(store.ignored().unwrap().is_empty());
    }

    #[test]
    fn a_program_is_not_a_game_until_the_player_says_so_again() {
        let store = store();
        store.set_ignored(&cs2(), true).unwrap();
        store.set_is_game(&cs2(), false).unwrap();
        assert_eq!(store.not_games().unwrap(), vec![cs2()]);
        store.set_is_game(&cs2(), true).unwrap();
        assert!(store.not_games().unwrap().is_empty());
        // What else the player chose for it is still there.
        assert_eq!(store.ignored().unwrap(), vec![cs2()]);
    }

    #[test]
    fn flags_default_until_set() {
        let store = store();
        assert!(store.flag("start_with_windows", true).unwrap());
        store.set_flag("start_with_windows", false).unwrap();
        assert!(!store.flag("start_with_windows", true).unwrap());
    }

    #[test]
    fn reference_round_trips() {
        let store = store();
        store
            .set_reference(Reference::new(Lufs::new(-18.0)))
            .unwrap();
        let picked = store.reference().unwrap().unwrap();
        assert!(close(picked.get().get(), -18.0));
    }

    #[test]
    fn the_journal_keeps_the_latest_of_each_volume() {
        let store = store();
        store.record_volume("game", 0.8, 0.2).unwrap();
        store.record_volume("game", 0.8, 0.4).unwrap();
        store.record_volume("voice chat", 1.0, 0.5).unwrap();
        let journal = store.journal().unwrap();
        assert_eq!(journal.len(), 2);
        assert_eq!(journal[0].volume, "game");
        assert!(close(journal[0].original, 0.8));
        assert!(journal[0].applied.is_some_and(|v| close(v, 0.4)));
    }

    #[test]
    fn recent_games_are_newest_first_and_updated_in_place() {
        let store = store();
        let r6 = GameId::Steam(SteamAppId::new(359_550));
        store
            .record_seen(&cs2(), "Counter-Strike 2", 1_000)
            .unwrap();
        store.record_seen(&r6, "Rainbow Six Siege", 2_000).unwrap();
        store
            .record_seen(&cs2(), "Counter-Strike 2", 3_000)
            .unwrap();
        let recent = store.recent().unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].game, cs2());
        assert_eq!(recent[0].last_seen_ms, 3_000);
    }

    #[test]
    fn a_database_from_an_older_version_keeps_its_games_and_volumes() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(MIGRATIONS[0]).unwrap();
        connection.execute_batch(MIGRATIONS[1]).unwrap();
        connection
            .execute_batch(
                r"PRAGMA user_version = 2;
                  INSERT INTO seen (game, title, gain, last_seen) VALUES ('steam:730', 'CS2', -5.0, 7);
                  INSERT INTO volume_journal (executable, original) VALUES ('c:\game.exe', 0.6);
                  INSERT INTO settings (key, value) VALUES ('reference_lufs', '-21'), ('launch_notice', '0');",
            )
            .unwrap();
        let store = Store::prepare(connection).unwrap();
        assert_eq!(store.recent().unwrap()[0].last_seen_ms, 7);
        let journal = store.journal().unwrap();
        assert_eq!(journal[0].volume, r"c:\game.exe");
        assert!(close(journal[0].original, 0.6));
        assert_eq!(journal[0].applied, None);
        // The reference meant something else before ADR 0012. The other preferences stay.
        assert_eq!(store.reference().unwrap(), None);
        assert!(!store.flag("launch_notice", true).unwrap());
    }

    #[test]
    fn migrations_are_idempotent_on_reopen() {
        let dir = std::env::temp_dir().join(format!("stapes-store-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("stapes.db");
        Store::open(&path)
            .unwrap()
            .save_measured(&cs2(), Lufs::new(-15.0))
            .unwrap();
        let reopened = Store::open(&path).unwrap();
        assert!(reopened.profiles(&cs2()).unwrap().measured.is_some());
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
