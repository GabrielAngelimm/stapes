//! The library art Steam keeps of each game, for the interface's windows to show.

use std::fs;
use std::path::{Path, PathBuf};

use stapes_core::GameId;
use stapes_ipc::GameArt;

use crate::steam;

/// The portrait art, by the names older and newer Steam versions give it.
const COVER_FILES: [&str; 2] = ["library_600x900.jpg", "library_capsule.jpg"];
/// The wide art with the game's logo, likewise.
const BANNER_FILES: [&str; 2] = ["header.jpg", "library_header.jpg"];
/// The full-screen art, without the logo.
const HERO_FILES: [&str; 1] = ["library_hero.jpg"];

/// The images Steam has already downloaded: Stapes shows them and never fetches one.
pub(crate) struct Artwork {
    cache: PathBuf,
}

impl Artwork {
    /// The cache of the Steam install on this PC.
    pub(crate) fn find() -> Self {
        Self::at(steam::steam_path().join("appcache").join("librarycache"))
    }

    fn at(cache: PathBuf) -> Self {
        Self { cache }
    }

    /// The images of one game. A game that is not from Steam has none.
    pub(crate) fn of(&self, game: &GameId) -> GameArt {
        let GameId::Steam(app_id) = game else {
            return GameArt::default();
        };
        let folders = folders(self.cache.join(app_id.get().to_string()));
        GameArt {
            cover: newest(&folders, &COVER_FILES),
            banner: newest(&folders, &BANNER_FILES),
            hero: newest(&folders, &HERO_FILES),
        }
    }
}

/// Where the images of a game may be: its own folder and, in newer Steam versions, a
/// subfolder for each image, named by its hash.
fn folders(game: PathBuf) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(&game)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect();
    folders.push(game);
    folders
}

/// The first name that exists. A game whose art changed may have the old image too: the most
/// recent one wins.
fn newest(folders: &[PathBuf], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        folders
            .iter()
            .map(|folder| folder.join(name))
            .filter_map(|path| Some((modified(&path)?, path)))
            .max_by_key(|(modified, _)| *modified)
            .map(|(_, path)| path.to_string_lossy().into_owned())
    })
}

fn modified(path: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use stapes_core::{ExecutableName, SteamAppId};

    use super::*;

    /// A Steam cache with the given files, removed when the test ends.
    struct Cache(PathBuf);

    impl Cache {
        fn with(name: &str, files: &[&str]) -> Self {
            let root =
                std::env::temp_dir().join(format!("stapes-artwork-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for file in files {
                let path = root.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, b"x").unwrap();
            }
            Self(root)
        }

        fn art(&self, app_id: u32) -> GameArt {
            Artwork::at(self.0.clone()).of(&GameId::Steam(SteamAppId::new(app_id)))
        }

        #[allow(clippy::unnecessary_wraps)]
        fn path(&self, file: &str) -> Option<String> {
            Some(self.0.join(file).to_string_lossy().into_owned())
        }
    }

    impl Drop for Cache {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn finds_every_image_in_either_layout() {
        let cache = Cache::with(
            "layouts",
            &[
                r"21690\library_600x900.jpg",
                r"21690\header.jpg",
                r"21690\library_hero.jpg",
                r"359550\5878a929\library_capsule.jpg",
                r"359550\cd31c5a1\library_header.jpg",
                r"359550\6a17af1c\library_hero.jpg",
            ],
        );
        assert_eq!(
            cache.art(21_690),
            GameArt {
                cover: cache.path(r"21690\library_600x900.jpg"),
                banner: cache.path(r"21690\header.jpg"),
                hero: cache.path(r"21690\library_hero.jpg"),
            }
        );
        assert_eq!(
            cache.art(359_550),
            GameArt {
                cover: cache.path(r"359550\5878a929\library_capsule.jpg"),
                banner: cache.path(r"359550\cd31c5a1\library_header.jpg"),
                hero: cache.path(r"359550\6a17af1c\library_hero.jpg"),
            }
        );
    }

    #[test]
    fn a_game_without_art_has_none() {
        let cache = Cache::with("missing", &[r"21690\header.jpg"]);
        assert_eq!(cache.art(21_690).cover, None);
        assert_eq!(cache.art(1), GameArt::default());
        let art = Artwork::at(cache.0.clone()).of(&GameId::Executable(
            ExecutableName::from_path("game.exe").unwrap(),
        ));
        assert_eq!(art, GameArt::default());
    }
}
