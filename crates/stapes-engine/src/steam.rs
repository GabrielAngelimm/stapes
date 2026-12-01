//! Finding the player's Steam libraries on disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use stapes_core::SteamAppId;

use stapes_steam::{AppManifest, Catalog, LibraryFolder, is_executable};

/// Where Steam installs itself when the registry says nothing.
const DEFAULT_STEAM_PATH: &str = r"C:\Program Files (x86)\Steam";

/// How deep to look for executables inside a game's folder. Deep enough for
/// layouts like Counter-Strike 2's `game\bin\win64\cs2.exe`.
const EXECUTABLE_DEPTH: usize = 4;

/// Why the Steam catalog could not be built.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SteamError {
    /// `libraryfolders.vdf` could not be read.
    #[error("could not read {path}: {source}")]
    Read {
        /// The file that failed.
        path: PathBuf,
        /// The I/O error.
        #[source]
        source: std::io::Error,
    },
    /// `libraryfolders.vdf` is not valid.
    #[error("invalid library list: {0}")]
    Library(#[from] stapes_steam::LibraryError),
}

/// Builds the catalog of installed Steam games.
///
/// Manifests that cannot be read are skipped with a warning: one broken game
/// must not hide the rest of the library.
pub(crate) fn load_catalog() -> Result<Catalog, SteamError> {
    let steam = steam_path();
    let list = steam.join("steamapps").join("libraryfolders.vdf");
    let contents =
        fs::read_to_string(&list).map_err(|source| SteamError::Read { path: list, source })?;
    let libraries = LibraryFolder::parse_all(&contents)?;
    let manifests: Vec<AppManifest> = libraries.iter().flat_map(read_manifests).collect();
    let catalog = Catalog::new(&libraries, &manifests);

    let started = Instant::now();
    let found: Vec<(SteamAppId, String)> = catalog
        .entries()
        .iter()
        .flat_map(|entry| {
            let mut names = Vec::new();
            find_executables(&entry.install_path, EXECUTABLE_DEPTH, &mut names);
            names.into_iter().map(move |name| (entry.app_id, name))
        })
        .collect();
    let catalog = catalog.with_executables(found);
    tracing::info!(
        executables = catalog.known_executables(),
        ms = started.elapsed().as_millis(),
        "indexed game executables"
    );
    Ok(catalog)
}

/// The file names of the `.exe` files in `folder` and its subfolders, `depth` levels down.
/// Folders that cannot be read are skipped.
fn find_executables(folder: &Path, depth: usize, names: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_dir() {
            if depth > 1 {
                find_executables(&entry.path(), depth - 1, names);
            }
        } else if is_executable(&name) {
            names.push(name);
        }
    }
}

/// The art Steam caches for each game, under `appcache\\librarycache`.
pub(crate) struct Covers {
    cache: PathBuf,
}

/// Cover files to look for, best first: the portrait library art (named `library_capsule` by
/// newer Steam versions), then the wide header.
const COVER_FILES: [&str; 4] = [
    "library_600x900.jpg",
    "library_capsule.jpg",
    "header.jpg",
    "library_header.jpg",
];

impl Covers {
    /// The cache of the Steam install on this PC.
    pub(crate) fn find() -> Self {
        Self::at(steam_path().join("appcache").join("librarycache"))
    }

    fn at(cache: PathBuf) -> Self {
        Self { cache }
    }

    /// A local image for the game, if Steam has one. Newer Steam versions keep each image
    /// in a subfolder named by its hash; the most recent one wins.
    pub(crate) fn of(&self, app_id: SteamAppId) -> Option<PathBuf> {
        let folder = self.cache.join(app_id.get().to_string());
        COVER_FILES.iter().find_map(|file| {
            let direct = folder.join(file);
            if direct.is_file() {
                return Some(direct);
            }
            fs::read_dir(&folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path().join(file))
                .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
                .max_by_key(|(modified, _)| *modified)
                .map(|(_, path)| path)
        })
    }
}

/// The Steam folder, from the registry, or the default install location.
fn steam_path() -> PathBuf {
    windows_registry::CURRENT_USER
        .open(r"Software\Valve\Steam")
        .and_then(|key| key.get_string("SteamPath"))
        .map_or_else(|_| PathBuf::from(DEFAULT_STEAM_PATH), PathBuf::from)
}

fn read_manifests(library: &LibraryFolder) -> Vec<AppManifest> {
    library
        .apps
        .iter()
        .filter_map(|app| {
            let path = manifest_path(&library.path, app.get());
            let contents = fs::read_to_string(&path).ok()?;
            match AppManifest::parse(&contents) {
                Ok(manifest) => Some(manifest),
                Err(error) => {
                    tracing::warn!(path = %path.display(), %error, "skipping unreadable app manifest");
                    None
                }
            }
        })
        .collect()
}

fn manifest_path(library: &Path, app_id: u32) -> PathBuf {
    library
        .join("steamapps")
        .join(format!("appmanifest_{app_id}.acf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("stapes-covers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn finds_the_portrait_art_in_either_layout() {
        let cache = scratch("layouts");
        fs::create_dir_all(cache.join("730")).unwrap();
        fs::write(cache.join("730").join("library_600x900.jpg"), b"x").unwrap();
        fs::create_dir_all(cache.join("359550").join("cf19498a")).unwrap();
        fs::write(
            cache
                .join("359550")
                .join("cf19498a")
                .join("library_600x900.jpg"),
            b"x",
        )
        .unwrap();
        let covers = Covers::at(cache.clone());
        assert_eq!(
            covers.of(SteamAppId::new(730)),
            Some(cache.join("730").join("library_600x900.jpg"))
        );
        assert_eq!(
            covers.of(SteamAppId::new(359_550)),
            Some(
                cache
                    .join("359550")
                    .join("cf19498a")
                    .join("library_600x900.jpg")
            )
        );
        let _ = fs::remove_dir_all(&cache);
    }

    #[test]
    fn falls_back_to_the_header_then_to_nothing() {
        let cache = scratch("fallback");
        fs::create_dir_all(cache.join("21690")).unwrap();
        fs::write(cache.join("21690").join("header.jpg"), b"x").unwrap();
        let covers = Covers::at(cache.clone());
        assert_eq!(
            covers.of(SteamAppId::new(21_690)),
            Some(cache.join("21690").join("header.jpg"))
        );
        assert_eq!(covers.of(SteamAppId::new(1)), None);
        let _ = fs::remove_dir_all(&cache);
    }
}
