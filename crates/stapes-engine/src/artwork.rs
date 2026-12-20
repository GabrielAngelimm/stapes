//! The library art Steam keeps of each game, for the interface's windows to show.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use stapes_core::GameId;
use stapes_ipc::{GameArt, GameKey};

/// The portrait art, by the names older and newer Steam versions give it.
const COVER_FILES: [&str; 2] = ["library_600x900.jpg", "library_capsule.jpg"];
/// The wide art with the game's logo, likewise.
const BANNER_FILES: [&str; 2] = ["header.jpg", "library_header.jpg"];
/// The full-screen art, without the logo.
const HERO_FILES: [&str; 1] = ["library_hero.jpg"];

/// The images Steam has already downloaded: Stapes shows them and never fetches one.
pub(crate) struct Artwork {
    folder: PathBuf,
    /// What was found so far. A game without images is looked up again: Steam may be
    /// downloading them right now.
    found: HashMap<GameKey, GameArt>,
}

impl Artwork {
    /// The images in the folder Steam keeps them in.
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            found: HashMap::new(),
        }
    }

    /// The images of one game. A game that is not from Steam has none.
    pub(crate) fn of(&mut self, game: &GameKey) -> GameArt {
        if let Some(art) = self.found.get(game) {
            return art.clone();
        }
        let Ok(GameId::Steam(app_id)) = game.0.parse() else {
            return GameArt::default();
        };
        let folders = folders(self.folder.join(app_id.to_string()));
        let art = GameArt {
            cover: newest(&folders, &COVER_FILES),
            banner: newest(&folders, &BANNER_FILES),
            hero: newest(&folders, &HERO_FILES),
        };
        if art != GameArt::default() {
            self.found.insert(game.clone(), art.clone());
        }
        art
    }

    /// Looks every game up again from now on, because Steam may have changed an image.
    pub(crate) fn forget(&mut self) {
        self.found.clear();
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

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir::TempDir;

    fn image(folder: &TempDir, file: &str) -> String {
        folder.write(file, "x").to_string_lossy().into_owned()
    }

    fn key(game: &str) -> GameKey {
        GameKey(game.into())
    }

    #[test]
    fn finds_every_image_in_either_layout() {
        let folder = TempDir::new("artwork-layouts");
        let older = GameArt {
            cover: Some(image(&folder, r"21690\library_600x900.jpg")),
            banner: Some(image(&folder, r"21690\header.jpg")),
            hero: Some(image(&folder, r"21690\library_hero.jpg")),
        };
        let newer = GameArt {
            cover: Some(image(&folder, r"359550\5878a929\library_capsule.jpg")),
            banner: Some(image(&folder, r"359550\cd31c5a1\library_header.jpg")),
            hero: Some(image(&folder, r"359550\6a17af1c\library_hero.jpg")),
        };
        let mut artwork = Artwork::new(folder.path().to_owned());
        assert_eq!(artwork.of(&key("steam:21690")), older);
        assert_eq!(artwork.of(&key("steam:359550")), newer);
    }

    #[test]
    fn a_game_without_images_is_looked_up_again() {
        let folder = TempDir::new("artwork-late");
        let mut artwork = Artwork::new(folder.path().to_owned());
        assert_eq!(artwork.of(&key("steam:21690")), GameArt::default());
        assert_eq!(artwork.of(&key("exe:game.exe")), GameArt::default());

        let banner = image(&folder, r"21690\header.jpg");
        assert_eq!(artwork.of(&key("steam:21690")).banner, Some(banner));

        // From then on it is remembered, until told otherwise.
        let cover = image(&folder, r"21690\library_600x900.jpg");
        assert_eq!(artwork.of(&key("steam:21690")).cover, None);
        artwork.forget();
        assert_eq!(artwork.of(&key("steam:21690")).cover, Some(cover));
    }
}
