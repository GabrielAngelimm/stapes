//! Which installed Steam game owns a given executable.

use std::collections::HashMap;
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
    /// How much disk it takes, in bytes.
    pub size_on_disk: u64,
}

/// Steam's shared installers (DirectX, Visual C++): listed like a game, but not one.
const STEAMWORKS_REDISTRIBUTABLES: SteamAppId = SteamAppId::new(228_980);

/// Steam tools installed like games: the shared installers, the Linux runtimes and Proton.
/// They never belong in the player's library, and their programs are not games.
const STEAM_TOOLS: [SteamAppId; 5] = [
    STEAMWORKS_REDISTRIBUTABLES,
    SteamAppId::new(1_070_560),
    SteamAppId::new(1_391_110),
    SteamAppId::new(1_493_710),
    SteamAppId::new(1_628_350),
];

/// Parts of executable names that mark a helper rather than the game itself: installers,
/// uninstallers, crash reporters, anti-cheat services, launchers, overlays and embedded web
/// views. Many of these ship with several games and with programs that are not games, so
/// trusting them could turn down the wrong program. Lowercase.
const HELPER_NAME_PARTS: &[&str] = &[
    "activation",
    "anticheat",
    "beservice",
    "cefsharp",
    "checker",
    "clean",
    "crash",
    "dump",
    "firewall",
    "helper",
    "install",
    "launcher",
    "overlay",
    "redist",
    "runtime",
    "setup",
    "splash",
    "support",
    "touchup",
    "unins",
    "update",
];

/// Whole executable names too common to point at a single game. Lowercase.
const GENERIC_EXECUTABLES: &[&str] = &["client.exe", "eos.exe", "game.exe", "server.exe"];

/// Every installed Steam game, ready to answer "who owns this executable?".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    entries: Vec<CatalogEntry>,
    /// Lowercase executable file name → index in `entries`, for names only one game has.
    by_executable: HashMap<String, usize>,
}

impl Catalog {
    /// Builds the catalog from the libraries and the manifests found in them.
    ///
    /// A manifest is matched to the library that lists its app id; manifests
    /// for games no library lists are ignored, and so are Steam's own tools.
    #[must_use]
    pub fn new(libraries: &[LibraryFolder], manifests: &[AppManifest]) -> Self {
        let mut entries: Vec<CatalogEntry> = manifests
            .iter()
            .filter(|manifest| !STEAM_TOOLS.contains(&manifest.app_id))
            .filter_map(|manifest| {
                let library = libraries
                    .iter()
                    .find(|l| l.apps.contains(&manifest.app_id))?;
                Some(CatalogEntry {
                    app_id: manifest.app_id,
                    name: manifest.name.clone(),
                    install_path: manifest.install_path(&library.path),
                    size_on_disk: manifest.size_on_disk,
                })
            })
            .collect();
        // Longest paths first, so a game nested inside another game's folder wins.
        entries.sort_by_key(|e| core::cmp::Reverse(e.install_path.as_os_str().len()));
        Self {
            entries,
            by_executable: HashMap::new(),
        }
    }

    /// Teaches the catalog the executables found inside each game's folder, as
    /// `(game, file name)` pairs, so a game that runs a copy of its executable from
    /// somewhere else is still recognized. Rainbow Six Siege does this: it runs
    /// `RainbowSix.exe` from `%LOCALAPPDATA%\Ubisoft\r6s\multiexe`.
    ///
    /// A name counts only when exactly one game has it and it is not generic
    /// (installers, crash reporters, anti-cheat services): a wrong match would turn
    /// down a program that is not a game.
    #[must_use]
    pub fn with_executables(
        mut self,
        found: impl IntoIterator<Item = (SteamAppId, String)>,
    ) -> Self {
        // `None` marks a name that more than one game has.
        let mut names: HashMap<String, Option<usize>> = HashMap::new();
        for (app_id, name) in found {
            let name = name.to_lowercase();
            if app_id == STEAMWORKS_REDISTRIBUTABLES
                || !is_executable(&name)
                || GENERIC_EXECUTABLES.contains(&name.as_str())
                || HELPER_NAME_PARTS.iter().any(|part| name.contains(part))
            {
                continue;
            }
            let Some(index) = self.entries.iter().position(|e| e.app_id == app_id) else {
                continue;
            };
            names
                .entry(name)
                .and_modify(|owner| {
                    if *owner != Some(index) {
                        *owner = None;
                    }
                })
                .or_insert(Some(index));
        }
        self.by_executable = names
            .into_iter()
            .filter_map(|(name, owner)| Some((name, owner?)))
            .collect();
        self
    }

    /// The game that owns `executable`, if any: the game whose install folder contains it,
    /// or else the only game whose folder has an executable with the same file name.
    ///
    /// Comparison ignores case and separator style, as Windows does.
    #[must_use]
    pub fn owner_of(&self, executable: &Path) -> Option<&CatalogEntry> {
        let normalized = normalize(executable);
        self.entries
            .iter()
            .find(|entry| {
                let folder = normalize(&entry.install_path);
                normalized
                    .strip_prefix(&folder)
                    .is_some_and(|rest| rest.starts_with('\\'))
            })
            .or_else(|| {
                let name = executable.file_name()?.to_string_lossy().to_lowercase();
                self.by_executable
                    .get(&name)
                    .map(|&index| &self.entries[index])
            })
    }

    /// How many executable names point at a single game.
    #[must_use]
    pub fn known_executables(&self) -> usize {
        self.by_executable.len()
    }

    /// All installed games.
    #[must_use]
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }
}

/// Whether a file name has the `.exe` extension, in any case.
#[must_use]
pub fn is_executable(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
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
                size_on_disk: 0,
            },
            AppManifest {
                app_id: SteamAppId::new(359_550),
                name: "Tom Clancy's Rainbow Six Siege".into(),
                install_dir: "Tom Clancy's Rainbow Six Siege".into(),
                size_on_disk: 0,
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

    fn with_executables(names: &[(u32, &str)]) -> Catalog {
        catalog().with_executables(
            names
                .iter()
                .map(|&(id, name)| (SteamAppId::new(id), name.to_owned())),
        )
    }

    #[test]
    fn a_copy_of_the_executable_outside_the_game_folder_is_recognized() {
        let catalog = with_executables(&[(359_550, "RainbowSix.exe"), (730, "cs2.exe")]);
        let exe = Path::new(r"C:\Users\player\AppData\Local\Ubisoft\r6s\multiexe\RainbowSix.exe");
        assert_eq!(
            catalog.owner_of(exe).map(|e| e.app_id),
            Some(SteamAppId::new(359_550))
        );
    }

    #[test]
    fn a_name_two_games_share_is_not_trusted() {
        let catalog = with_executables(&[(359_550, "Engine.exe"), (730, "engine.exe")]);
        assert!(
            catalog
                .owner_of(Path::new(r"C:\Elsewhere\Engine.exe"))
                .is_none()
        );
        assert_eq!(catalog.known_executables(), 0);
    }

    #[test]
    fn generic_names_and_redistributables_are_never_trusted() {
        let catalog = with_executables(&[
            (359_550, "UbisoftConnectInstaller.exe"),
            (359_550, "unins000.exe"),
            (359_550, "RainbowSixHelper.exe"),
            (1_812_620, "CefSharp.BrowserSubprocess.exe"),
            (730, "CrashReportClient.exe"),
            (730, "EpicWebHelper.exe"),
            (359_550, "datapc64.forge"),
            (228_980, "DXSETUP.exe"),
            (228_980, "vcredist_x64.exe"),
        ]);
        assert_eq!(catalog.known_executables(), 0);
    }

    #[test]
    fn steam_tools_are_not_games() {
        let libraries = vec![LibraryFolder {
            path: PathBuf::from(r"C:\Program Files (x86)\Steam"),
            apps: vec![SteamAppId::new(228_980), SteamAppId::new(1_493_710)],
        }];
        let manifests = vec![
            AppManifest {
                app_id: SteamAppId::new(228_980),
                name: "Steamworks Common Redistributables".into(),
                install_dir: "Steamworks Shared".into(),
                size_on_disk: 0,
            },
            AppManifest {
                app_id: SteamAppId::new(1_493_710),
                name: "Proton Experimental".into(),
                install_dir: "Proton - Experimental".into(),
                size_on_disk: 0,
            },
        ];
        let catalog = Catalog::new(&libraries, &manifests);
        assert!(catalog.entries().is_empty());
        let installer = Path::new(
            r"C:\Program Files (x86)\Steam\steamapps\common\Steamworks Shared\_CommonRedist\DXSETUP.exe",
        );
        assert!(catalog.owner_of(installer).is_none());
    }

    #[test]
    fn the_folder_wins_over_the_name() {
        let catalog = with_executables(&[(359_550, "cs2.exe")]);
        let exe = Path::new(
            r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe",
        );
        assert_eq!(
            catalog.owner_of(exe).map(|e| e.app_id),
            Some(SteamAppId::new(730))
        );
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
