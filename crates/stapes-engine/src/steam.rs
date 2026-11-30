//! Finding the player's Steam libraries on disk.

use std::fs;
use std::path::{Path, PathBuf};

use stapes_steam::{AppManifest, Catalog, LibraryFolder};

/// Where Steam installs itself when the registry says nothing.
const DEFAULT_STEAM_PATH: &str = r"C:\Program Files (x86)\Steam";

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
    Ok(Catalog::new(&libraries, &manifests))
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
