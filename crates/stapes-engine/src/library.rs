//! The main window's library: every game Stapes knows, ready to draw.
//!
//! Built only while the main window is open and only when something changed, so it
//! costs nothing while the player games.

use std::collections::HashSet;
use std::path::PathBuf;

use stapes_core::{GameId, SteamAppId};
use stapes_ipc::{GameKey, Library, LibraryGame};
use stapes_steam::CatalogEntry;
use stapes_store::SeenGame;

use crate::knowledge::Knowledge;
use crate::view;

/// Builds the library from the installed Steam games and the games Stapes has seen.
///
/// Installed games come first in the list, then games seen before that are no longer
/// installed (or that the player added by executable). `cover` finds a game's art.
pub(crate) fn build(
    installed: &[CatalogEntry],
    seen: &[SeenGame],
    knowledge: &Knowledge,
    cover: impl Fn(SteamAppId) -> Option<PathBuf>,
) -> Library {
    let mut listed: HashSet<GameId> = HashSet::new();
    let mut games = Vec::with_capacity(installed.len());
    for entry in installed {
        let game = GameId::Steam(entry.app_id);
        let last_seen = seen.iter().find(|s| s.game == game);
        games.push(row(
            &game,
            &entry.name,
            last_seen,
            knowledge,
            cover(entry.app_id),
        ));
        listed.insert(game);
    }
    for game in seen {
        if listed.insert(game.game.clone()) {
            let art = match game.game {
                GameId::Steam(app_id) => cover(app_id),
                GameId::Executable(_) => None,
            };
            games.push(row(&game.game, &game.title, Some(game), knowledge, art));
        }
    }
    Library { games }
}

fn row(
    game: &GameId,
    title: &str,
    seen: Option<&SeenGame>,
    knowledge: &Knowledge,
    cover: Option<PathBuf>,
) -> LibraryGame {
    let profile = knowledge.profile(game);
    let adjustment = knowledge.adjustment(game);
    LibraryGame {
        game: GameKey(game.to_string()),
        title: title.to_owned(),
        ignored: knowledge.is_ignored(game),
        loudness_lufs: profile.map(|p| p.loudness.get()),
        gain_db: profile.map(|p| knowledge.policy().gain_for(p.loudness, adjustment).get()),
        adjustment_db: adjustment.get().get(),
        source: view::source(adjustment, profile),
        last_seen_ms: seen.map(|s| s.last_seen_ms),
        cover: cover.map(|path| path.to_string_lossy().into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use stapes_core::{Decibels, LoudnessProfile, Lufs, Timing};
    use stapes_ipc::ProfileSourceView;
    use stapes_steam::Catalog;
    use stapes_store::Store;

    use super::*;

    fn entry(app_id: u32, name: &str) -> CatalogEntry {
        CatalogEntry {
            app_id: SteamAppId::new(app_id),
            name: name.into(),
            install_path: PathBuf::from(format!(r"C:\Steam\common\{name}")),
        }
    }

    fn seen(game: GameId, title: &str, last_seen_ms: u64) -> SeenGame {
        SeenGame {
            game,
            title: title.into(),
            gain: Decibels::ZERO,
            last_seen_ms,
        }
    }

    fn knowledge(store: &Store) -> Knowledge {
        Knowledge::load(store, Catalog::default(), Vec::new(), Timing::default()).unwrap()
    }

    #[test]
    fn a_game_never_opened_has_no_gain_and_no_date() {
        let store = Store::open_in_memory().unwrap();
        let library = build(
            &[entry(730, "Counter-Strike 2")],
            &[],
            &knowledge(&store),
            |_| None,
        );
        let game = &library.games[0];
        assert_eq!(game.game, GameKey("steam:730".into()));
        assert_eq!(game.gain_db, None);
        assert_eq!(game.last_seen_ms, None);
        assert_eq!(game.source, ProfileSourceView::Unknown);
    }

    #[test]
    fn a_measured_game_gets_the_gain_stapes_plays_it_at() {
        let store = Store::open_in_memory().unwrap();
        let game = GameId::Steam(SteamAppId::new(359_550));
        let mut knowledge = knowledge(&store);
        knowledge.record_measured(&game, LoudnessProfile::measured(Lufs::new(-9.0)));
        let library = build(
            &[entry(359_550, "Rainbow Six Siege")],
            &[seen(game, "Rainbow Six Siege", 42)],
            &knowledge,
            |id| Some(PathBuf::from(format!(r"C:\covers\{}.jpg", id.get()))),
        );
        let row = &library.games[0];
        // Against jump scares, a game at −9 LUFS (12 dB above −21) is cut to 4 dB above.
        assert!((row.gain_db.unwrap() - -8.0).abs() < 1e-4);
        assert_eq!(row.last_seen_ms, Some(42));
        assert_eq!(row.cover.as_deref(), Some(r"C:\covers\359550.jpg"));
    }

    #[test]
    fn a_quiet_game_is_never_turned_up() {
        let store = Store::open_in_memory().unwrap();
        let game = GameId::Steam(SteamAppId::new(304_390));
        let mut knowledge = knowledge(&store);
        knowledge.record_measured(&game, LoudnessProfile::measured(Lufs::new(-27.0)));
        let library = build(&[entry(304_390, "FOR HONOR")], &[], &knowledge, |_| None);
        assert_eq!(library.games[0].gain_db, Some(0.0));
    }

    #[test]
    fn games_seen_but_no_longer_installed_are_listed_once() {
        let store = Store::open_in_memory().unwrap();
        let installed = GameId::Steam(SteamAppId::new(730));
        let removed = GameId::Steam(SteamAppId::new(21_690));
        let library = build(
            &[entry(730, "Counter-Strike 2")],
            &[
                seen(installed, "Counter-Strike 2", 2),
                seen(removed, "Resident Evil 5", 1),
            ],
            &knowledge(&store),
            |_| None,
        );
        let titles: Vec<&str> = library.games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Counter-Strike 2", "Resident Evil 5"]);
    }
}
