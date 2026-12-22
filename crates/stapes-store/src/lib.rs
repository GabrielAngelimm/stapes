//! The local database: everything Stapes remembers between runs.
//!
//! One SQLite file in `%LOCALAPPDATA%\Stapes\stapes.db`, with versioned migrations and WAL
//! mode. It holds how loud each game is, what the player chose for it, the preferences and the
//! **volume journal**: the volume each game had before Stapes changed it, so it can always be
//! put back (ADR 0005 and 0010).

mod schema;

use core::time::Duration;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};
use stapes_core::{Adjustment, Decibels, GameId, Lufs, Reference, Volume};

/// How long to wait for another program that is using the file.
const BUSY_FOR: Duration = Duration::from_secs(2);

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
    /// The file opened, but what is inside does not add up.
    #[error("the database is damaged: {0}")]
    Damaged(String),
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

impl StoreError {
    fn is_damage(&self) -> bool {
        match self {
            Self::Sqlite(error) => matches!(
                error.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ),
            Self::Damaged(_) => true,
            Self::TooNew { .. } => false,
        }
    }
}

/// What went wrong with the file. Stapes protects the games all the same.
#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    /// It was damaged, so Stapes started over with an empty one.
    #[error(
        "started over with an empty database ({reason}); the old one, beside it, is {}",
        kept_at.file_name().unwrap_or_default().display()
    )]
    StartedOver {
        /// What was wrong.
        reason: StoreError,
        /// Where the damaged file is now.
        kept_at: PathBuf,
    },
    /// It cannot be used now, so it was left as it is and everything is forgotten at the end
    /// of this run.
    #[error("nothing will be remembered after this run: {0}")]
    InMemory(StoreError),
}

/// A game Stapes managed before, for the "Recentes" list.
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
    /// What the player had chosen.
    pub original: Volume,
    /// What Stapes last set. `None` in entries written before Stapes recorded it.
    pub applied: Option<Volume>,
}

/// The local database.
#[derive(Debug)]
pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens the database, creating it if there is none. What is in the file never keeps Stapes
    /// from protecting the games: a damaged one is set aside and started over, and one that
    /// cannot be used now gives way to a database in memory. Either way, says what happened.
    ///
    /// # Errors
    ///
    /// Fails only if not even a database in memory opens.
    pub fn open(path: &Path) -> Result<(Self, Option<Trouble>), StoreError> {
        let reason = match Self::open_file(path) {
            Ok(store) => return Ok((store, None)),
            Err(reason) => reason,
        };
        if reason.is_damage()
            && let Ok(kept_at) = set_aside(path)
            && let Ok(store) = Self::open_file(path)
        {
            // Often nothing can be read in it, and then there is nothing to bring.
            let _ = store.bring_journal_from(&kept_at);
            return Ok((store, Some(Trouble::StartedOver { reason, kept_at })));
        }
        Ok((Self::open_in_memory()?, Some(Trouble::InMemory(reason))))
    }

    /// Opens a database that is forgotten when it closes.
    ///
    /// # Errors
    ///
    /// Fails only if SQLite cannot allocate it.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::on(Connection::open_in_memory()?)
    }

    fn open_file(path: &Path) -> Result<Self, StoreError> {
        let connection = connect(path)?;
        let check: String = connection.pragma_query_value(None, "quick_check", |row| row.get(0))?;
        if check != "ok" {
            return Err(StoreError::Damaged(check));
        }
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        Self::on(connection)
    }

    fn on(mut connection: Connection) -> Result<Self, StoreError> {
        schema::upgrade(&mut connection)?;
        Ok(Self { connection })
    }

    /// Brings the volume journal over from a damaged database, if it can still be read. The
    /// power may have gone out with a game open, and then only it knows the game's own volume.
    fn bring_journal_from(&self, damaged: &Path) -> Result<(), StoreError> {
        let connection = connect(damaged)?;
        for entry in (Self { connection }).journal()? {
            let applied = entry.applied.unwrap_or(entry.original);
            self.record_volume(&entry.volume, entry.original, applied)?;
        }
        Ok(())
    }

    /// How loud each game measured on this computer is.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn readings(&self) -> Result<Vec<(GameId, Lufs)>, StoreError> {
        self.by_game("SELECT game, loudness FROM readings", |row| {
            Ok(Lufs::new(real(row, 1)?))
        })
    }

    /// Remembers how loud a game is, replacing what was known.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn save_reading(&self, game: &GameId, loudness: Lufs) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO readings (game, loudness) VALUES (?1, ?2)
             ON CONFLICT (game) DO UPDATE SET
                 loudness = excluded.loudness, measured_at = unixepoch()",
            params![game.to_string(), f64::from(loudness.get())],
        )?;
        Ok(())
    }

    /// Forgets how loud a game is, so it is measured again the next time it opens.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn forget_reading(&self, game: &GameId) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM readings WHERE game = ?1", [game.to_string()])?;
        Ok(())
    }

    /// Every fine tuning the player set.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn adjustments(&self) -> Result<Vec<(GameId, Adjustment)>, StoreError> {
        self.by_game("SELECT game, db FROM adjustments", |row| {
            Ok(Adjustment::new(Decibels::new(real(row, 1)?)))
        })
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

    /// The reference loudness, if the player picked one.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn reference(&self) -> Result<Option<Reference>, StoreError> {
        Ok(self
            .setting(REFERENCE_KEY)?
            .and_then(|value| value.parse().ok())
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
        let seen = self.by_game(
            "SELECT game, title, last_seen FROM seen ORDER BY last_seen DESC",
            |row| Ok((row.get(1)?, row.get::<_, i64>(2)?)),
        )?;
        Ok(seen
            .into_iter()
            .map(|(game, (title, last_seen))| SeenGame {
                game,
                title,
                last_seen_ms: u64::try_from(last_seen).unwrap_or(0),
            })
            .collect())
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
        original: Volume,
        applied: Volume,
    ) -> Result<(), StoreError> {
        self.connection
            .prepare_cached(
                "INSERT INTO volume_journal (volume, original, applied) VALUES (?1, ?2, ?3)
                 ON CONFLICT (volume) DO UPDATE SET
                     original = excluded.original, applied = excluded.applied, changed_at = unixepoch()",
            )?
            .execute(params![
                volume,
                f64::from(original.get()),
                f64::from(applied.get())
            ])?;
        Ok(())
    }

    /// Every volume Stapes ever changed.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub fn journal(&self) -> Result<Vec<JournalEntry>, StoreError> {
        // Without the index, the table alone is enough to read it in a damaged file.
        let mut statement = self.connection.prepare(
            "SELECT volume, original, applied FROM volume_journal NOT INDEXED ORDER BY volume",
        )?;
        let rows = statement.query_map([], |row| {
            let applied: Option<f64> = row.get(2)?;
            Ok(JournalEntry {
                volume: row.get(0)?,
                original: Volume::new(real(row, 1)?),
                applied: applied.map(|applied| Volume::new(narrow(applied))),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The games in one of the tables that only list games.
    fn games_in(&self, table: &str) -> Result<Vec<GameId>, StoreError> {
        let games = self.by_game(&format!("SELECT game FROM {table}"), |_| Ok(()))?;
        Ok(games.into_iter().map(|(game, ())| game).collect())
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

    /// The rows of a query whose first column is a game. Skips the ones whose game this version
    /// cannot read.
    fn by_game<T>(
        &self,
        sql: &str,
        read: impl Fn(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<(GameId, T)>, StoreError> {
        let mut statement = self.connection.prepare(sql)?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, String>(0)?, read(row)?)))?;
        let mut games = Vec::new();
        for row in rows {
            let (key, value) = row?;
            if let Ok(game) = key.parse() {
                games.push((game, value));
            }
        }
        Ok(games)
    }
}

/// Connects to a database on disk, as the only program that uses it. That also spares SQLite
/// the file it shares memory through, which cannot be created on a full disk.
fn connect(path: &Path) -> Result<Connection, StoreError> {
    let connection = Connection::open(path).map_err(without_the_path)?;
    connection.busy_timeout(BUSY_FOR)?;
    connection.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    Ok(connection)
}

/// SQLite's message for a file that does not open ends with where it is, and the player's name is
/// in there. The code says what happened by itself.
fn without_the_path(error: rusqlite::Error) -> rusqlite::Error {
    match error {
        rusqlite::Error::SqliteFailure(code, _) => rusqlite::Error::SqliteFailure(code, None),
        other => other,
    }
}

/// A number in a row.
fn real(row: &Row<'_>, column: usize) -> rusqlite::Result<f32> {
    row.get(column).map(narrow)
}

/// SQLite stores every number as `f64`. LUFS, dB and volumes are small and were `f32` before.
#[allow(clippy::cast_possible_truncation)]
fn narrow(value: f64) -> f32 {
    value as f32
}

/// Moves a damaged database out of the way, for a new one to take its place. Returns where it
/// is now.
fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let kept_at = path.with_extension("damaged.db");
    // The companions go first: what is in an old `-wal` would be written into the new database.
    for companion in ["-wal", "-shm", ""] {
        let moved = std::fs::rename(
            with_suffix(path, companion),
            with_suffix(&kept_at, companion),
        );
        match moved {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(kept_at)
}

fn with_suffix(path: &Path, suffix: &str) -> OsString {
    let mut path = path.as_os_str().to_owned();
    path.push(suffix);
    path
}

#[cfg(test)]
mod tests {
    use std::io::{Seek, SeekFrom, Write};

    use stapes_core::SteamAppId;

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

    /// Runs `test` with the path of a database in a folder of its own.
    fn on_disk(name: &str, test: impl FnOnce(&Path)) {
        let folder = std::env::temp_dir().join(format!("stapes-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        test(&folder.join("stapes.db"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn new_database_is_empty_with_defaults() {
        let store = store();
        assert!(store.readings().unwrap().is_empty());
        assert!(store.adjustments().unwrap().is_empty());
        assert!(store.journal().unwrap().is_empty());
        assert_eq!(store.reference().unwrap(), None);
    }

    #[test]
    fn measuring_again_replaces_the_old_reading() {
        let store = store();
        store.save_reading(&cs2(), Lufs::new(-22.5)).unwrap();
        store.save_reading(&cs2(), Lufs::new(-14.0)).unwrap();
        assert_eq!(store.readings().unwrap(), vec![(cs2(), Lufs::new(-14.0))]);
        store.forget_reading(&cs2()).unwrap();
        assert!(store.readings().unwrap().is_empty());
    }

    #[test]
    fn rows_about_games_this_version_cannot_read_are_skipped() {
        let store = store();
        store.save_reading(&cs2(), Lufs::new(-14.0)).unwrap();
        store
            .connection
            .execute_batch("INSERT INTO readings (game, loudness) VALUES ('epic:1', -9)")
            .unwrap();
        assert_eq!(store.readings().unwrap().len(), 1);
    }

    #[test]
    fn adjustments_are_stored_and_cleared() {
        let store = store();
        let quieter = Adjustment::new(Decibels::new(-1.5));
        store.set_adjustment(&cs2(), quieter).unwrap();
        assert_eq!(store.adjustments().unwrap(), vec![(cs2(), quieter)]);
        store.set_adjustment(&cs2(), Adjustment::NONE).unwrap();
        assert!(store.adjustments().unwrap().is_empty());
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
    fn text_settings_are_stored_and_replaced() {
        let store = store();
        assert_eq!(store.setting("theme").unwrap(), None);
        store.set_setting("theme", "light").unwrap();
        store.set_setting("theme", "dark").unwrap();
        assert_eq!(store.setting("theme").unwrap().as_deref(), Some("dark"));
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
        let picked = Reference::new(Lufs::new(-18.25));
        store.set_reference(picked).unwrap();
        assert_eq!(store.reference().unwrap(), Some(picked));
    }

    #[test]
    fn the_journal_keeps_the_latest_of_each_volume() {
        let store = store();
        let record = |volume, original, applied| {
            store
                .record_volume(volume, Volume::new(original), Volume::new(applied))
                .unwrap();
        };
        record("game", 0.8, 0.2);
        record("game", 0.8, 0.4);
        record("voice chat", 1.0, 0.5);
        let journal = store.journal().unwrap();
        assert_eq!(journal.len(), 2);
        assert_eq!(journal[0].volume, "game");
        assert!(close(journal[0].original.get(), 0.8));
        assert!(journal[0].applied.is_some_and(|v| close(v.get(), 0.4)));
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
    fn what_was_saved_is_there_the_next_time() {
        on_disk("reopen", |path| {
            let (store, trouble) = Store::open(path).unwrap();
            assert!(trouble.is_none());
            store.save_reading(&cs2(), Lufs::new(-15.0)).unwrap();
            drop(store);
            let (store, trouble) = Store::open(path).unwrap();
            assert!(trouble.is_none());
            assert_eq!(store.readings().unwrap().len(), 1);
        });
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_started_over() {
        on_disk("damaged", |path| {
            std::fs::write(path, b"this is not a database, whatever its name says").unwrap();
            let (store, trouble) = Store::open(path).unwrap();
            let kept_at = match trouble {
                Some(Trouble::StartedOver { kept_at, .. }) => Some(kept_at),
                _ => None,
            };
            let damaged = std::fs::read(kept_at.unwrap()).unwrap();
            assert!(damaged.starts_with(b"this is not"));
            store.save_reading(&cs2(), Lufs::new(-15.0)).unwrap();
            drop(store);
            // The new one is a database like any other.
            let (store, trouble) = Store::open(path).unwrap();
            assert!(trouble.is_none());
            assert_eq!(store.readings().unwrap().len(), 1);
        });
    }

    #[test]
    fn the_volumes_of_a_damaged_file_are_not_lost() {
        on_disk("damaged-volumes", |path| {
            let (store, _) = Store::open(path).unwrap();
            let (own, applied) = (Volume::new(0.8), Volume::new(0.2));
            store.record_volume("game", own, applied).unwrap();
            let table = "SELECT rootpage FROM sqlite_schema WHERE name = 'settings'";
            let page: u32 = store.connection.query_row(table, [], |r| r.get(0)).unwrap();
            let size: u32 = store
                .connection
                .pragma_query_value(None, "page_size", |r| r.get(0))
                .unwrap();
            drop(store);
            let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
            file.seek(SeekFrom::Start(u64::from((page - 1) * size)))
                .unwrap();
            file.write_all(&[0xFF; 64]).unwrap();
            drop(file);

            let (store, trouble) = Store::open(path).unwrap();
            assert!(matches!(trouble, Some(Trouble::StartedOver { .. })));
            let journal = store.journal().unwrap();
            assert_eq!(journal.len(), 1);
            assert_eq!(journal[0].original, own);
            assert_eq!(journal[0].applied, Some(applied));
        });
    }

    #[test]
    fn a_full_disk_does_not_hide_what_is_known() {
        on_disk("full-disk", |path| {
            let (store, _) = Store::open(path).unwrap();
            store.save_reading(&cs2(), Lufs::new(-15.0)).unwrap();
            drop(store);
            // SQLite would keep its shared memory here, and now it cannot.
            std::fs::create_dir(with_suffix(path, "-shm")).unwrap();
            let (store, trouble) = Store::open(path).unwrap();
            assert!(trouble.is_none(), "{trouble:?}");
            assert_eq!(store.readings().unwrap().len(), 1);
        });
    }

    #[test]
    fn a_file_that_does_not_open_is_told_without_the_folder_of_the_player() {
        on_disk("nowhere", |path| {
            let nowhere = path.with_file_name("Maria").join("stapes.db");
            let (_, trouble) = Store::open(&nowhere).unwrap();
            let told = trouble.unwrap().to_string();
            assert!(told.contains("unable to open"), "{told}");
            assert!(!told.contains("Maria"), "{told}");
        });
    }

    #[test]
    fn a_file_that_cannot_be_used_now_is_left_as_it_is() {
        on_disk("newer", |path| {
            let newer = Connection::open(path).unwrap();
            newer.pragma_update(None, "user_version", 999).unwrap();
            drop(newer);
            let (store, trouble) = Store::open(path).unwrap();
            assert!(matches!(
                trouble,
                Some(Trouble::InMemory(StoreError::TooNew { .. }))
            ));
            // It works all the same, for this run.
            store.save_reading(&cs2(), Lufs::new(-15.0)).unwrap();
            assert_eq!(store.readings().unwrap().len(), 1);
            let untouched = Connection::open(path).unwrap();
            let version: i64 = untouched
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(version, 999);
        });
    }
}
