//! The local database: everything Stapes remembers between runs.
//!
//! One SQLite file in `%LOCALAPPDATA%\Stapes\stapes.db`, with versioned
//! migrations and WAL mode. It holds loudness profiles (measured here and
//! cached from the community), per-game fine tuning, ignored games, the
//! reference loudness and the **volume journal**: the volume each app had
//! before Stapes first changed it, so it can always be put back (ADR 0005).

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
];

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
    /// The gain it had the last time it played.
    pub gain: Decibels,
    /// When it was last seen, in Unix milliseconds.
    pub last_seen_ms: u64,
}

/// An app whose original volume Stapes must be able to restore.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalEntry {
    /// Full path of the executable, lowercased.
    pub executable: String,
    /// The mixer volume (0.0 to 1.0) it had before Stapes changed it.
    pub original: f32,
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
        let mut statement = self.connection.prepare("SELECT game FROM ignored")?;
        let keys: Vec<String> = statement
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(keys.iter().filter_map(|key| key.parse().ok()).collect())
    }

    /// Marks or unmarks a game as ignored.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_ignored(&self, game: &GameId, ignored: bool) -> Result<(), StoreError> {
        let sql = if ignored {
            "INSERT OR IGNORE INTO ignored (game) VALUES (?1)"
        } else {
            "DELETE FROM ignored WHERE game = ?1"
        };
        self.connection.execute(sql, [game.to_string()])?;
        Ok(())
    }

    /// The reference loudness ([`Reference::DEFAULT`] until the player picks one).
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn reference(&self) -> Result<Reference, StoreError> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [REFERENCE_KEY],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value
            .and_then(|v| v.parse::<f32>().ok())
            .map_or(Reference::DEFAULT, |v| Reference::new(Lufs::new(v))))
    }

    /// Stores the reference loudness.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_reference(&self, reference: Reference) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![REFERENCE_KEY, reference.get().get().to_string()],
        )?;
        Ok(())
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
        let value: Option<String> = self
            .connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(value.map_or(default, |v| v == "1"))
    }

    /// Stores a yes/no preference.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn set_flag(&self, key: &str, value: bool) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, if value { "1" } else { "0" }],
        )?;
        Ok(())
    }

    /// Remembers that a game played just now, with the gain it had.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn record_seen(
        &self,
        game: &GameId,
        title: &str,
        gain: Decibels,
        now_ms: u64,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO seen (game, title, gain, last_seen) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (game) DO UPDATE SET
                 title = excluded.title, gain = excluded.gain, last_seen = excluded.last_seen",
            params![
                game.to_string(),
                title,
                f64::from(gain.get()),
                i64::try_from(now_ms).unwrap_or(i64::MAX)
            ],
        )?;
        Ok(())
    }

    /// The games seen most recently, newest first.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn recent(&self, limit: usize) -> Result<Vec<SeenGame>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT game, title, gain, last_seen FROM seen ORDER BY last_seen DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([i64::try_from(limit).unwrap_or(i64::MAX)], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        let mut games = Vec::new();
        for row in rows {
            let (key, title, gain, last_seen) = row?;
            if let Ok(game) = key.parse() {
                games.push(SeenGame {
                    game,
                    title,
                    gain: decibels(gain),
                    last_seen_ms: u64::try_from(last_seen).unwrap_or(0),
                });
            }
        }
        Ok(games)
    }

    /// Records an app's volume before Stapes changes it.
    ///
    /// Only the first recording counts: later calls for the same executable
    /// keep the true original instead of a volume Stapes already set.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn remember_original(&self, executable: &str, amplitude: f32) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO volume_journal (executable, original) VALUES (?1, ?2)",
            params![
                executable.to_lowercase(),
                f64::from(amplitude.clamp(0.0, 1.0))
            ],
        )?;
        Ok(())
    }

    /// The volume an app had before Stapes changed it, if recorded.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn original(&self, executable: &str) -> Result<Option<f32>, StoreError> {
        let value: Option<f64> = self
            .connection
            .query_row(
                "SELECT original FROM volume_journal WHERE executable = ?1",
                [executable.to_lowercase()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.map(amplitude))
    }

    /// Every app whose original volume is still recorded.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn journal(&self) -> Result<Vec<JournalEntry>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT executable, original FROM volume_journal ORDER BY executable")?;
        let rows = statement.query_map([], |row| {
            Ok(JournalEntry {
                executable: row.get(0)?,
                original: amplitude(row.get(1)?),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Forgets an app's original volume, once it was restored.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn forget_original(&self, executable: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "DELETE FROM volume_journal WHERE executable = ?1",
            [executable.to_lowercase()],
        )?;
        Ok(())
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
        assert_eq!(store.setting("mode").unwrap(), None);
        store.set_setting("mode", "levelAll").unwrap();
        store.set_setting("mode", "againstJumpScares").unwrap();
        assert_eq!(
            store.setting("mode").unwrap().as_deref(),
            Some("againstJumpScares")
        );
    }

    #[test]
    fn new_database_is_empty_with_defaults() {
        let store = store();
        assert_eq!(store.profiles(&cs2()).unwrap(), GameProfiles::default());
        assert_eq!(store.adjustment(&cs2()).unwrap(), Adjustment::NONE);
        assert_eq!(store.reference().unwrap(), Reference::DEFAULT);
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
        assert!(close(store.reference().unwrap().get().get(), -18.0));
    }

    #[test]
    fn journal_keeps_the_first_original_volume() {
        let store = store();
        let exe = r"D:\SteamLibrary\steamapps\common\Game\Game.exe";
        store.remember_original(exe, 0.8).unwrap();
        // Stapes already lowered it; a second recording must not overwrite the true original.
        store.remember_original(exe, 0.1).unwrap();
        assert!(
            store
                .original(&exe.to_uppercase())
                .unwrap()
                .is_some_and(|v| close(v, 0.8))
        );
        assert_eq!(store.journal().unwrap().len(), 1);
        store.forget_original(exe).unwrap();
        assert!(store.original(exe).unwrap().is_none());
    }

    #[test]
    fn recent_games_are_newest_first_and_updated_in_place() {
        let store = store();
        let r6 = GameId::Steam(SteamAppId::new(359_550));
        store
            .record_seen(&cs2(), "Counter-Strike 2", Decibels::new(-5.0), 1_000)
            .unwrap();
        store
            .record_seen(&r6, "Rainbow Six Siege", Decibels::new(-8.6), 2_000)
            .unwrap();
        store
            .record_seen(&cs2(), "Counter-Strike 2", Decibels::new(-4.5), 3_000)
            .unwrap();
        let recent = store.recent(5).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].game, cs2());
        assert!(close(recent[0].gain.get(), -4.5));
        assert_eq!(store.recent(1).unwrap().len(), 1);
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
