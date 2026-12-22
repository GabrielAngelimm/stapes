//! The game images the windows may load: a web view reads no file it was not allowed to.

use std::collections::HashSet;
use std::path::{Component, Path, Prefix};
use std::sync::{Mutex, PoisonError};

use stapes_ipc::{GameArt, ToUi};
use tauri::{AppHandle, Manager};

/// The only kinds of file a game's images may be.
const ART_EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];

/// The images the windows may load already: a message comes at every step of a volume change,
/// and allowing a file reads the disk.
#[derive(Debug, Default)]
pub(crate) struct AllowedArt(Mutex<HashSet<String>>);

impl AllowedArt {
    /// The images of a message that were in none before it.
    fn take_new<'a>(&self, message: &'a ToUi) -> Vec<&'a str> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let images = art_in(message).into_iter().flat_map(GameArt::paths);
        images
            .filter(|image| !known.contains(*image) && known.insert((*image).to_owned()))
            .collect()
    }
}

/// Lets the windows load the images a message brings from Steam's cache: only the files the
/// engine listed, never their folders.
pub(crate) fn allow_art(app: &AppHandle, message: &ToUi) {
    let new = app.state::<AllowedArt>().take_new(message);
    for image in new.into_iter().map(Path::new).filter(|path| is_art(path)) {
        let _ = app.asset_protocol_scope().allow_file(image);
    }
}

/// The images of every game in a message.
fn art_in(message: &ToUi) -> Vec<&GameArt> {
    match message {
        ToUi::Snapshot(snapshot) => {
            let open = snapshot.sessions.iter().map(|session| &session.art);
            open.chain(snapshot.recent.iter().map(|game| &game.art))
                .collect()
        }
        ToUi::GameOpened(session) => vec![&session.art],
        ToUi::Library(library) => library.games.iter().map(|game| &game.art).collect(),
        _ => Vec::new(),
    }
}

/// Whether a path is an image in a drive of this computer.
fn is_art(path: &Path) -> bool {
    let is_in_a_drive = path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
        );
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    is_in_a_drive
        && ART_EXTENSIONS
            .iter()
            .any(|allowed| extension.eq_ignore_ascii_case(allowed))
}

#[cfg(test)]
mod tests {
    use stapes_ipc::{GameKey, SessionState, SessionView};

    use super::*;

    #[test]
    fn each_image_is_allowed_only_once() {
        let allowed = AllowedArt::default();
        let opened = |banner: &str| {
            ToUi::GameOpened(SessionView {
                id: 1,
                game: GameKey("steam:730".to_owned()),
                title: "Jogo".to_owned(),
                state: SessionState::Protecting,
                gain_db: 0.0,
                adjustment_db: 0.0,
                loudness_lufs: None,
                art: GameArt {
                    cover: Some(r"C:\art\cover.jpg".to_owned()),
                    banner: Some(banner.to_owned()),
                    hero: None,
                },
            })
        };
        let first = opened(r"C:\art\banner.jpg");
        assert_eq!(
            allowed.take_new(&first),
            [r"C:\art\cover.jpg", r"C:\art\banner.jpg"]
        );
        assert!(allowed.take_new(&first).is_empty());
        assert_eq!(
            allowed.take_new(&opened(r"C:\art\new.jpg")),
            [r"C:\art\new.jpg"]
        );
    }

    #[test]
    fn only_images_in_a_drive_of_this_computer_are_art() {
        assert!(is_art(Path::new(r"C:\Steam\appcache\librarycache\730.JPG")));
        assert!(!is_art(Path::new(r"librarycache\730.jpg")));
        assert!(!is_art(Path::new(r"C:730.jpg")));
        assert!(!is_art(Path::new(r"\\server\share\730.jpg")));
        assert!(!is_art(Path::new(r"C:\Windows\System32\config\SAM")));
    }
}
