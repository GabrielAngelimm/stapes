//! The main window's library: every game Stapes knows, ready to draw.
//!
//! Built only while the main window is open and only when something changed, so it
//! costs nothing while the player games. Whoever sends it adds each game's images.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use stapes_core::{Decibels, GameId};
use stapes_ipc::{GameArt, GameKey, Library, LibraryGame};
use stapes_store::SeenGame;

use crate::knowledge::Knowledge;

/// Builds the library from the installed Steam games and the games Stapes has `seen`.
///
/// Installed games come first in the list, the biggest first, and then the others seen before,
/// like one that is no longer installed.
pub(crate) fn build(knowledge: &Knowledge, seen: &[SeenGame]) -> Library {
    let mut installed: Vec<_> = knowledge.catalog().games().iter().collect();
    installed.sort_by_key(|game| Reverse(game.size_on_disk));
    let seen_games: HashMap<_, _> = seen.iter().map(|seen| (&seen.game, seen)).collect();
    let mut listed = HashSet::new();
    let mut games = Vec::with_capacity(installed.len());
    for installed in installed {
        let game = GameId::Steam(installed.app_id);
        let last_seen = seen_games.get(&game).copied();
        games.push(row(knowledge, &game, &installed.name, last_seen));
        listed.insert(game);
    }
    for seen in seen {
        if listed.insert(seen.game.clone()) {
            games.push(row(knowledge, &seen.game, &seen.title, Some(seen)));
        }
    }
    Library { games }
}

fn row(knowledge: &Knowledge, game: &GameId, title: &str, seen: Option<&SeenGame>) -> LibraryGame {
    let reading = knowledge.reading(game);
    LibraryGame {
        game: GameKey(game.to_string()),
        title: title.to_owned(),
        is_game: knowledge.is_game(game),
        ignored: knowledge.is_ignored(game),
        loudness_lufs: reading.map(|reading| reading.loudness.get()),
        gain_db: knowledge.gain(game).map(Decibels::get),
        adjustment_db: knowledge.adjustment(game).get().get(),
        last_seen_ms: seen.map(|seen| seen.last_seen_ms),
        art: GameArt::default(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use stapes_core::{Lufs, Reading, SteamAppId, Timing};
    use stapes_steam::{AppManifest, Catalog, InstalledGame};
    use stapes_store::Store;

    use super::*;

    const SIEGE: SteamAppId = SteamAppId::new(359_550);
    const FOR_HONOR: SteamAppId = SteamAppId::new(304_390);

    /// A library with these games, as `(id, name, size)`.
    fn knowledge(installed: &[(SteamAppId, &str, u64)]) -> Knowledge {
        let games = installed.iter().map(|&(app_id, name, size_on_disk)| {
            let manifest = AppManifest {
                app_id,
                name: name.into(),
                install_dir: name.into(),
                size_on_disk,
            };
            InstalledGame::new(Path::new(r"C:\Steam"), manifest).unwrap()
        });
        let store = Store::open_in_memory().unwrap();
        Knowledge::load(&store, Catalog::new(games), Vec::new(), Timing::default()).unwrap()
    }

    fn siege() -> Knowledge {
        knowledge(&[(SIEGE, "Rainbow Six Siege", 54)])
    }

    fn measured(knowledge: &mut Knowledge, game: SteamAppId, loudness: f32) {
        let reading = Reading {
            loudness: Lufs::new(loudness),
            is_final: true,
        };
        knowledge.set_reading(&GameId::Steam(game), reading);
    }

    fn seen(game: SteamAppId, title: &str, last_seen_ms: u64) -> SeenGame {
        SeenGame {
            game: GameId::Steam(game),
            title: title.into(),
            last_seen_ms,
        }
    }

    fn titles(library: &Library) -> Vec<&str> {
        library.games.iter().map(|g| g.title.as_str()).collect()
    }

    #[test]
    fn a_game_never_opened_has_no_gain_and_no_date() {
        let library = build(&siege(), &[]);
        let game = &library.games[0];
        assert_eq!(game.game, GameKey("steam:359550".into()));
        assert_eq!(game.gain_db, None);
        assert_eq!(game.last_seen_ms, None);
    }

    #[test]
    fn a_measured_game_gets_the_gain_stapes_plays_it_at() {
        let mut knowledge = siege();
        measured(&mut knowledge, SIEGE, -9.0);
        let library = build(&knowledge, &[seen(SIEGE, "Rainbow Six Siege", 42)]);
        let row = &library.games[0];
        // −9 LUFS is 11 dB above the default reference.
        assert!((row.gain_db.unwrap() - -11.0).abs() < 1e-4);
        assert_eq!(row.last_seen_ms, Some(42));
    }

    #[test]
    fn a_quiet_game_is_never_turned_up() {
        let mut knowledge = siege();
        measured(&mut knowledge, SIEGE, -27.0);
        assert_eq!(build(&knowledge, &[]).games[0].gain_db, Some(0.0));
    }

    #[test]
    fn what_the_player_wants_left_alone_says_so() {
        let mut knowledge = knowledge(&[(SIEGE, "Rainbow Six Siege", 54), (FOR_HONOR, "DSX", 1)]);
        measured(&mut knowledge, SIEGE, -9.0);
        knowledge.set_ignored(&GameId::Steam(SIEGE), true);
        knowledge.set_is_game(&GameId::Steam(FOR_HONOR), false);
        let library = build(&knowledge, &[]);
        let [ignored, not_a_game] = library.games.as_slice() else {
            panic!("expected two games");
        };
        assert!(ignored.ignored && ignored.is_game);
        assert_eq!(ignored.gain_db, Some(0.0));
        assert!(!not_a_game.is_game && !not_a_game.ignored);
    }

    #[test]
    fn the_biggest_games_come_first_and_the_ones_not_installed_last() {
        let knowledge = knowledge(&[
            (SIEGE, "Rainbow Six Siege", 54),
            (FOR_HONOR, "FOR HONOR", 128),
        ]);
        let library = build(
            &knowledge,
            &[
                seen(SteamAppId::new(21_690), "Resident Evil 5", 2),
                seen(SIEGE, "Rainbow Six Siege", 1),
            ],
        );
        let expected = ["FOR HONOR", "Rainbow Six Siege", "Resident Evil 5"];
        assert_eq!(titles(&library), expected);
    }
}
