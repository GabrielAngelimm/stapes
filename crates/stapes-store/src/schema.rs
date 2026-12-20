//! The shape of the database, and how an older one is brought up to date.

use rusqlite::Connection;

use crate::StoreError;

/// Applied in order: index `n` takes a database from version `n` to `n + 1`. A migration never
/// changes once released, so it may use words and numbers the code no longer does.
pub(crate) const MIGRATIONS: &[&str] = &[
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
    // Every reading is from this computer, and one taken in a faint menu is not the last word
    // (ADR 0005).
    r"
    CREATE TABLE readings (
        game        TEXT    PRIMARY KEY,
        loudness    REAL    NOT NULL,
        is_final    INTEGER NOT NULL CHECK (is_final IN (0, 1)),
        measured_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    INSERT INTO readings (game, loudness, is_final, measured_at)
        SELECT game, loudness, loudness >= -35.0, updated_at FROM profiles WHERE source = 'measured';
    DROP TABLE profiles;
",
];

/// Brings a database to the current schema. All of it or nothing: a failure halfway leaves the
/// file as it was.
pub(crate) fn upgrade(connection: &mut Connection) -> Result<(), StoreError> {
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    /// A database as version `version` of the schema left it, with some rows in it.
    fn old_database(version: usize, rows: &str) -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        for migration in &MIGRATIONS[..version] {
            connection.execute_batch(migration).unwrap();
        }
        connection
            .pragma_update(None, "user_version", i64::try_from(version).unwrap())
            .unwrap();
        connection.execute_batch(rows).unwrap();
        connection
    }

    #[test]
    fn an_old_database_keeps_its_games_and_volumes() {
        let old = old_database(
            2,
            r"INSERT INTO seen (game, title, gain, last_seen) VALUES ('steam:730', 'CS2', -5.0, 7);
              INSERT INTO volume_journal (executable, original) VALUES ('c:\game.exe', 0.6);
              INSERT INTO settings (key, value) VALUES ('reference_lufs', '-21'), ('launch_notice', '0');",
        );
        let store = Store::on(old).unwrap();
        assert_eq!(store.recent().unwrap()[0].last_seen_ms, 7);
        let journal = store.journal().unwrap();
        assert_eq!(journal[0].volume, r"c:\game.exe");
        assert!((journal[0].original.get() - 0.6).abs() < 1e-4);
        assert_eq!(journal[0].applied, None);
        // The reference meant something else before ADR 0012. The other preferences stay.
        assert_eq!(store.reference().unwrap(), None);
        assert!(!store.flag("launch_notice", true).unwrap());
    }

    #[test]
    fn readings_survive_and_the_faint_ones_are_not_final() {
        let old = old_database(
            6,
            r"INSERT INTO profiles (game, source, loudness, measurements) VALUES
                  ('steam:730', 'measured', -20.5, NULL),
                  ('steam:730', 'community', -19.0, 40),
                  ('steam:304390', 'measured', -42.5, NULL);",
        );
        let mut readings = Store::on(old).unwrap().readings().unwrap();
        readings.sort_by(|(_, a), (_, b)| b.loudness.get().total_cmp(&a.loudness.get()));
        assert_eq!(readings.len(), 2);
        assert!((readings[0].1.loudness.get() - -20.5).abs() < 1e-4);
        assert!(readings[0].1.is_final);
        assert!(!readings[1].1.is_final);
    }

    #[test]
    fn a_database_from_a_newer_stapes_is_left_alone() {
        let newer = Connection::open_in_memory().unwrap();
        newer.pragma_update(None, "user_version", 999).unwrap();
        assert!(matches!(
            Store::on(newer),
            Err(StoreError::TooNew { found: 999, .. })
        ));
    }
}
