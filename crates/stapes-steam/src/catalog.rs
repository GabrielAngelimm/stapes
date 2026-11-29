//! Which installed Steam game owns a given executable.

use std::path::{Path, PathBuf};

use stapes_core::SteamAppId;

use crate::library::LibraryFolder;
use crate::manifest::AppManifest;

/// One installed game and where it lives on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    /// The game's Steam id.
    pub app_id: SteamAppId,
    /// The name shown in the Steam library.
    pub name: String,
    /// The game's folder, such as `D:\SteamLibrary\steamapps\common\Hades II`.
    pub install_path: PathBuf,
}

/// Every installed Steam game, ready to answer "who owns this executable?".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    entries: Vec<CatalogEntry>,
}

impl Catalog {
    /// Builds the catalog from the libraries and the manifests found in them.
    ///
    /// A manifest is matched to the library that lists its app id; manifests
    /// for games no library lists are ignored.
    #[must_use]
    pub fn new(libraries: &[LibraryFolder], manifests: &[AppManifest]) -> Self {
        let mut entries: Vec<CatalogEntry> = manifests
            .iter()
            .filter_map(|manifest| {
                let library = libraries
                    .iter()
                    .find(|l| l.apps.contains(&manifest.app_id))?;
                Some(CatalogEntry {
                    app_id: manifest.app_id,
                    name: manifest.name.clone(),
                    install_path: manifest.install_path(&library.path),
                })
            })
            .collect();
        // Longest paths first, so a game nested inside another game's folder wins.
        entries.sort_by_key(|e| core::cmp::Reverse(e.install_path.as_os_str().len()));
        Self { entries }
    }

    /// The game whose install folder contains `executable`, if any.
    ///
    /// Comparison ignores case and separator style, as Windows does.
    #[must_use]
    pub fn owner_of(&self, executable: &Path) -> Option<&CatalogEntry> {
        let executable = normalize(executable);
        self.entries.iter().find(|entry| {
            let folder = normalize(&entry.install_path);
            executable
                .strip_prefix(&folder)
                .is_some_and(|rest| rest.starts_with('\\'))
        })
    }

    /// All installed games.
    #[must_use]
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }
}

/// Lowercase, backslash-separated, without a trailing separator.
fn normalize(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    text.trim_end_matches('\\').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        let libraries = vec![
            LibraryFolder {
                path: PathBuf::from(r"C:\Program Files (x86)\Steam"),
                apps: vec![SteamAppId::new(730)],
            },
            LibraryFolder {
                path: PathBuf::from(r"D:\SteamLibrary"),
                apps: vec![SteamAppId::new(359_550)],
            },
        ];
        let manifests = vec![
            AppManifest {
                app_id: SteamAppId::new(730),
                name: "Counter-Strike 2".into(),
                install_dir: "Counter-Strike Global Offensive".into(),
            },
            AppManifest {
                app_id: SteamAppId::new(359_550),
                name: "Tom Clancy's Rainbow Six Siege".into(),
                install_dir: "Tom Clancy's Rainbow Six Siege".into(),
            },
        ];
        Catalog::new(&libraries, &manifests)
    }

    #[test]
    fn finds_the_game_that_owns_an_executable() {
        let exe = Path::new(
            r"d:\steamlibrary\steamapps\common\Tom Clancy's Rainbow Six Siege\RainbowSix.exe",
        );
        assert_eq!(
            catalog().owner_of(exe).map(|e| e.app_id),
            Some(SteamAppId::new(359_550))
        );
    }

    #[test]
    fn matches_nested_executables_and_forward_slashes() {
        let exe = Path::new(
            "C:/Program Files (x86)/Steam/steamapps/common/Counter-Strike Global Offensive/game/bin/win64/cs2.exe",
        );
        assert_eq!(
            catalog().owner_of(exe).map(|e| e.name.as_str()),
            Some("Counter-Strike 2")
        );
    }

    #[test]
    fn a_similar_folder_name_is_not_a_match() {
        let exe = Path::new(
            r"D:\SteamLibrary\steamapps\common\Tom Clancy's Rainbow Six Siege Tools\x.exe",
        );
        assert!(catalog().owner_of(exe).is_none());
    }

    #[test]
    fn games_outside_steam_have_no_owner() {
        assert!(
            catalog()
                .owner_of(Path::new(r"C:\Games\Other\other.exe"))
                .is_none()
        );
    }
}
