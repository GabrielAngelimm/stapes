//! The main window's library: every game Stapes knows, ready to draw.
//!
//! Built only while the main window is open and only when something changed, so it
//! costs nothing while the player games.

use std::cmp::Reverse;
use std::collections::HashSet;

use stapes_core::GameId;
use stapes_ipc::{GameArt, GameKey, Library, LibraryGame};
use stapes_steam::CatalogEntry;
use stapes_store::SeenGame;

use crate::knowledge::Knowledge;
use crate::view;

/// Builds the library from the installed Steam games and the games Stapes has seen.
///
/// Installed games come first in the list, the biggest first, and then games seen before
/// that are no longer installed (or that the player added by executable). `art` finds a
/// game's images.
pub(crate) fn build(
    installed: &[CatalogEntry],
    seen: &[SeenGame],
    knowledge: &Knowledge,
    art: impl Fn(&GameId) -> GameArt,
) -> Library {
    let mut listed: HashSet<GameId> = HashSet::new();
    let mut games = Vec::with_capacity(installed.len());
    let mut installed: Vec<&CatalogEntry> = installed.iter().collect();
    installed.sort_by_key(|entry| Reverse(entry.size_on_disk));
    for entry in installed {
        let game = GameId::Steam(entry.app_id);
        let last_seen = seen.iter().find(|s| s.game == game);
        games.push(row(&game, &entry.name, last_seen, knowledge, art(&game)));
        listed.insert(game);
    }
    for game in seen {
        if listed.insert(game.game.clone()) {
            let art = art(&game.game);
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
    art: GameArt,
) -> LibraryGame {
    let profile = knowledge.profile(game);
    let adjustment = knowledge.adjustment(game);
    LibraryGame {
        game: GameKey(game.to_string()),
        title: title.to_owned(),
        is_game: knowledge.is_game(game),
        ignored: knowledge.is_ignored(game),
        loudness_lufs: profile.map(|p| p.loudness.get()),
        gain_db: view::known_gain(game, knowledge),
        adjustment_db: adjustment.get().get(),
        source: view::source(adjustment, profile),
        last_seen_ms: seen.map(|s| s.last_seen_ms),
        art,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use stapes_core::{Lufs, SteamAppId, Timing};
    use stapes_ipc::ProfileSourceView;
    use stapes_steam::Catalog;
    use stapes_store::Store;

    use super::*;

    fn entry(app_id: u32, name: &str) -> CatalogEntry {
        CatalogEntry {
            app_id: SteamAppId::new(app_id),
            name: name.into(),
            install_path: PathBuf::from(format!(r"C:\Steam\common\{name}")),
            size_on_disk: 0,
        }
    }

    fn seen(game: GameId, title: &str, last_seen_ms: u64) -> SeenGame {
        SeenGame {
            game,
            title: title.into(),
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
            |_| GameArt::default(),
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
        knowledge.record_measured(&game, Lufs::new(-9.0));
        let library = build(
            &[entry(359_550, "Rainbow Six Siege")],
            &[seen(game, "Rainbow Six Siege", 42)],
            &knowledge,
            |game| GameArt {
                cover: Some(format!("{game}.jpg")),
                ..GameArt::default()
            },
        );
        let row = &library.games[0];
        // −9 LUFS is 11 dB above the default reference.
        assert!((row.gain_db.unwrap() - -11.0).abs() < 1e-4);
        assert_eq!(row.last_seen_ms, Some(42));
        assert_eq!(row.art.cover.as_deref(), Some("steam:359550.jpg"));
    }

    #[test]
    fn a_game_left_as_it_is_plays_at_its_own_volume() {
        let store = Store::open_in_memory().unwrap();
        let game = GameId::Steam(SteamAppId::new(359_550));
        let mut knowledge = knowledge(&store);
        knowledge.record_measured(&game, Lufs::new(-9.0));
        knowledge.set_ignored(&game, true);
        let library = build(
            &[entry(359_550, "Rainbow Six Siege")],
            &[],
            &knowledge,
            |_| GameArt::default(),
        );
        assert!(library.games[0].ignored);
        assert_eq!(library.games[0].gain_db, Some(0.0));
    }

    #[test]
    fn a_program_that_is_not_a_game_is_listed_as_such() {
        let store = Store::open_in_memory().unwrap();
        let program = GameId::Steam(SteamAppId::new(1_812_620));
        let mut knowledge = knowledge(&store);
        knowledge.set_is_game(&program, false);
        let installed = [entry(1_812_620, "DSX"), entry(730, "Counter-Strike 2")];
        let library = build(&installed, &[], &knowledge, |_| GameArt::default());
        let games: Vec<bool> = library.games.iter().map(|g| g.is_game).collect();
        assert_eq!(games, [false, true]);
    }

    #[test]
    fn a_quiet_game_is_never_turned_up() {
        let store = Store::open_in_memory().unwrap();
        let game = GameId::Steam(SteamAppId::new(304_390));
        let mut knowledge = knowledge(&store);
        knowledge.record_measured(&game, Lufs::new(-27.0));
        let library = build(&[entry(304_390, "FOR HONOR")], &[], &knowledge, |_| {
            GameArt::default()
        });
        assert_eq!(library.games[0].gain_db, Some(0.0));
    }

    #[test]
    fn the_biggest_installed_games_come_first() {
        let store = Store::open_in_memory().unwrap();
        let sized = |app_id, name, size_on_disk| CatalogEntry {
            size_on_disk,
            ..entry(app_id, name)
        };
        let installed = [sized(620, "Portal 2", 12), sized(304_390, "FOR HONOR", 128)];
        let library = build(&installed, &[], &knowledge(&store), |_| GameArt::default());
        let titles: Vec<&str> = library.games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["FOR HONOR", "Portal 2"]);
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
            |_| GameArt::default(),
        );
        let titles: Vec<&str> = library.games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["Counter-Strike 2", "Resident Evil 5"]);
    }
}
