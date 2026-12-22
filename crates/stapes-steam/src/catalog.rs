//! Which installed Steam game owns a given executable.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use stapes_core::SteamAppId;

use crate::manifest::AppManifest;

/// Steam's own tools, installed like games: the shared installers (DirectX, Visual C++), the
/// Linux runtimes and Proton. They do not belong in the player's library, and their programs
/// are not games.
const STEAM_TOOLS: [SteamAppId; 5] = [
    SteamAppId::new(228_980),
    SteamAppId::new(1_070_560),
    SteamAppId::new(1_391_110),
    SteamAppId::new(1_493_710),
    SteamAppId::new(1_628_350),
];

/// Parts of executable names that mark a helper rather than the game itself: installers,
/// uninstallers, crash reporters, anti-cheat services, launchers, overlays and embedded web
/// views. Lowercase.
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

/// Names too common to point at a single game: some games ship a browser, a video player, a
/// runtime, an emulator or a server under the name everyone else uses. Lowercase.
const GENERIC_EXECUTABLES: &[&str] = &[
    "chrome.exe",
    "client.exe",
    "dosbox.exe",
    "electron.exe",
    "eos.exe",
    "ffmpeg.exe",
    "ffplay.exe",
    "firefox.exe",
    "game.exe",
    "java.exe",
    "javaw.exe",
    "mpv.exe",
    "msedge.exe",
    "msedgewebview2.exe",
    "node.exe",
    "nw.exe",
    "python.exe",
    "pythonw.exe",
    "qtwebengineprocess.exe",
    "scummvm.exe",
    "server.exe",
    "vlc.exe",
];

/// One installed game and where it lives on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledGame {
    /// The game's Steam id.
    pub app_id: SteamAppId,
    /// The name shown in the Steam library.
    pub name: String,
    /// The game's folder, such as `D:\SteamLibrary\steamapps\common\Hades II`.
    pub folder: PathBuf,
    /// How much disk it takes, in bytes.
    pub size_on_disk: u64,
    /// What every path inside the folder starts with, [`normalized`].
    prefix: String,
    /// The file names that tell its programs apart, lowercase.
    executables: Vec<String>,
}

impl InstalledGame {
    /// The game a manifest describes, in the library it was found in. `None` for Steam's own
    /// tools.
    #[must_use]
    pub fn new(library: &Path, manifest: AppManifest) -> Option<Self> {
        if STEAM_TOOLS.contains(&manifest.app_id) {
            return None;
        }
        let folder = library
            .join("steamapps")
            .join("common")
            .join(manifest.install_dir);
        Some(Self {
            app_id: manifest.app_id,
            name: manifest.name,
            size_on_disk: manifest.size_on_disk,
            prefix: normalized(&folder) + "\\",
            folder,
            executables: Vec::new(),
        })
    }

    /// Takes in the file names found inside the game's folder, so a copy of its executable
    /// that runs from somewhere else is still recognized. Rainbow Six Siege does this: it runs
    /// `RainbowSix.exe` from `%LOCALAPPDATA%\Ubisoft\r6s\multiexe`.
    ///
    /// Helpers and generic names do not count: many ship with several games and with programs
    /// that are not games, so a match could turn down the wrong program.
    #[must_use]
    pub fn with_files(mut self, names: impl IntoIterator<Item = String>) -> Self {
        self.executables = names
            .into_iter()
            .map(|name| name.to_lowercase())
            .filter(|name| is_executable(name) && helper_parts(name).next().is_none())
            .filter(|name| !GENERIC_EXECUTABLES.contains(&name.as_str()))
            .collect();
        self.executables.sort();
        self.executables.dedup();
        self
    }

    /// Whether a program is inside the game's folder, in any case and separator style.
    #[must_use]
    pub fn contains(&self, executable: &Path) -> bool {
        normalized(executable).starts_with(&self.prefix)
    }

    /// Whether a program of the game looks like a helper that comes with it, such as a launcher,
    /// and not like the game itself. Its name tells, so a word the game has in its own name says
    /// nothing: the program of *Crash Bandicoot* is not a crash reporter.
    #[must_use]
    pub fn is_helper(&self, program: &str) -> bool {
        let title = self.name.to_lowercase();
        helper_parts(program).any(|part| !title.contains(part))
    }

    /// The file names that tell its programs apart, lowercase. Empty until someone
    /// [looks](Self::with_files).
    #[must_use]
    pub fn executables(&self) -> &[String] {
        &self.executables
    }
}

/// Every installed Steam game, ready to answer "who owns this executable?".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    /// The deepest folders first, so a game nested inside another game's folder wins.
    games: Vec<InstalledGame>,
}

impl Catalog {
    /// Builds the catalog of the given games. A game listed twice, as Steam may leave one that
    /// moved to another library, counts once.
    #[must_use]
    pub fn new(games: impl IntoIterator<Item = InstalledGame>) -> Self {
        let mut listed = HashSet::new();
        let mut games: Vec<_> = games
            .into_iter()
            .filter(|game| listed.insert(game.app_id))
            .collect();
        games.sort_by_key(|game| Reverse(game.prefix.len()));
        Self { games }
    }

    /// Adds a game installed after the catalog was built. If it was there already, what is
    /// known now takes the place of what was known then.
    pub fn add(&mut self, game: InstalledGame) {
        *self = Self::new(std::iter::once(game).chain(std::mem::take(&mut self.games)));
    }

    /// The game that owns `executable`, if any: the one whose folder contains it or else, by
    /// its file name, the only game that has an executable called that. If several do (a game
    /// and its test server), it is the one Steam says is `running`.
    ///
    /// Comparison ignores case and separator style, as Windows does.
    #[must_use]
    pub fn owner_of(
        &self,
        executable: &Path,
        running: impl FnOnce() -> Option<SteamAppId>,
    ) -> Option<&InstalledGame> {
        let path = normalized(executable);
        if let Some(game) = self
            .games
            .iter()
            .find(|game| path.starts_with(&game.prefix))
        {
            return Some(game);
        }
        let name = path.rsplit('\\').next()?;
        let namesakes: Vec<_> = self
            .games
            .iter()
            .filter(|game| game.executables.iter().any(|executable| executable == name))
            .collect();
        match namesakes.as_slice() {
            [] => None,
            [only] => Some(only),
            several => {
                let running = running()?;
                several.iter().copied().find(|game| game.app_id == running)
            }
        }
    }

    /// The game with this Steam id, if it is installed.
    #[must_use]
    pub fn get(&self, app_id: SteamAppId) -> Option<&InstalledGame> {
        self.games.iter().find(|game| game.app_id == app_id)
    }

    /// Every installed game.
    #[must_use]
    pub fn games(&self) -> &[InstalledGame] {
        &self.games
    }
}

/// Whether a file name has the `.exe` extension, in any case.
#[must_use]
pub fn is_executable(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

/// The parts of a file name that mark a helper.
fn helper_parts(name: &str) -> impl Iterator<Item = &'static str> + use<> {
    let name = name.to_lowercase();
    let parts = HELPER_NAME_PARTS.iter().copied();
    parts.filter(move |part| name.contains(part))
}

/// Lowercase, backslash-separated, without a trailing separator.
fn normalized(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\").to_lowercase();
    text.trim_end_matches('\\').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CS2: SteamAppId = SteamAppId::new(730);
    const SIEGE: SteamAppId = SteamAppId::new(359_550);
    const SIEGE_TEST_SERVER: SteamAppId = SteamAppId::new(623_990);
    /// Where Rainbow Six Siege really runs.
    const SIEGE_COPY: &str = r"C:\Users\player\AppData\Local\Ubisoft\r6s\multiexe\RainbowSix.exe";

    fn installed(library: &str, app_id: SteamAppId, name: &str, folder: &str) -> InstalledGame {
        let manifest = AppManifest {
            app_id,
            name: name.into(),
            install_dir: folder.into(),
            size_on_disk: 0,
        };
        InstalledGame::new(Path::new(library), manifest).unwrap()
    }

    fn siege() -> InstalledGame {
        let name = "Tom Clancy's Rainbow Six Siege";
        installed(r"D:\SteamLibrary", SIEGE, name, name)
    }

    fn catalog() -> Catalog {
        let cs2 = installed(
            r"C:\Program Files (x86)\Steam",
            CS2,
            "Counter-Strike 2",
            "Counter-Strike Global Offensive",
        );
        Catalog::new([cs2, siege()])
    }

    fn with_files(game: InstalledGame, names: &[&str]) -> InstalledGame {
        game.with_files(names.iter().map(|&name| name.to_owned()))
    }

    fn owner(catalog: &Catalog, executable: &str) -> Option<SteamAppId> {
        let game = catalog.owner_of(Path::new(executable), || None);
        game.map(|game| game.app_id)
    }

    #[test]
    fn finds_the_game_that_owns_an_executable() {
        let catalog = catalog();
        let exe = r"d:\steamlibrary\steamapps\common\Tom Clancy's Rainbow Six Siege\RainbowSix.exe";
        assert_eq!(owner(&catalog, exe), Some(SIEGE));
        // Deep inside the folder, and with the other kind of slash.
        let exe = "C:/Program Files (x86)/Steam/steamapps/common/Counter-Strike Global Offensive/game/bin/win64/cs2.exe";
        assert_eq!(owner(&catalog, exe), Some(CS2));
    }

    #[test]
    fn a_similar_folder_name_is_not_a_match() {
        let exe = r"D:\SteamLibrary\steamapps\common\Tom Clancy's Rainbow Six Siege Tools\x.exe";
        assert_eq!(owner(&catalog(), exe), None);
        assert_eq!(owner(&catalog(), r"C:\Games\Other\other.exe"), None);
    }

    #[test]
    fn a_game_installed_later_is_found_too_and_listed_once() {
        let mut catalog = catalog();
        let hades = SteamAppId::new(1_145_350);
        let exe = r"D:\SteamLibrary\steamapps\common\Hades II\Ship\Hades2.exe";
        assert_eq!(owner(&catalog, exe), None);
        // First in one library, and then moved to another.
        for library in [r"C:\Games", r"D:\SteamLibrary"] {
            catalog.add(installed(library, hades, "Hades II", "Hades II"));
        }
        assert_eq!(catalog.games().len(), 3);
        assert_eq!(owner(&catalog, exe), Some(hades));
        assert_eq!(catalog.get(hades).unwrap().name, "Hades II");
    }

    #[test]
    fn a_copy_of_the_executable_outside_the_game_folder_is_recognized() {
        let mut catalog = catalog();
        assert_eq!(owner(&catalog, SIEGE_COPY), None);
        catalog.add(with_files(siege(), &["RainbowSix.exe", "RainbowSix.exe"]));
        assert_eq!(
            catalog.get(SIEGE).unwrap().executables(),
            ["rainbowsix.exe"]
        );
        assert_eq!(owner(&catalog, SIEGE_COPY), Some(SIEGE));
    }

    #[test]
    fn a_name_two_games_share_belongs_to_the_one_that_is_running() {
        let name = "Tom Clancy's Rainbow Six Siege - Test Server";
        let test_server = installed(r"D:\SteamLibrary", SIEGE_TEST_SERVER, name, name);
        let catalog =
            Catalog::new([siege(), test_server].map(|game| with_files(game, &["RainbowSix.exe"])));
        let running = |game| {
            let owner = catalog.owner_of(Path::new(SIEGE_COPY), || game);
            owner.map(|game| game.app_id)
        };
        assert_eq!(running(None), None);
        assert_eq!(running(Some(SIEGE_TEST_SERVER)), Some(SIEGE_TEST_SERVER));
        assert_eq!(running(Some(CS2)), None);
    }

    #[test]
    fn helpers_and_generic_names_are_never_trusted() {
        let names = [
            "UbisoftConnectInstaller.exe",
            "unins000.exe",
            "RainbowSixHelper.exe",
            "CefSharp.BrowserSubprocess.exe",
            "CrashReportClient.exe",
            "javaw.exe",
            "datapc64.forge",
        ];
        let catalog = Catalog::new([with_files(siege(), &names)]);
        for name in names {
            assert_eq!(owner(&catalog, &format!(r"C:\Elsewhere\{name}")), None);
        }
    }

    #[test]
    fn a_word_of_the_games_own_name_does_not_make_a_helper() {
        let name = "Crash Bandicoot N. Sane Trilogy";
        let crash = installed(r"D:\SteamLibrary", SteamAppId::new(731_490), name, name);
        assert!(!crash.is_helper("CrashBandicootNSaneTrilogy.exe"));
        assert!(crash.is_helper("CrashBandicootLauncher.exe"));
        assert!(siege().is_helper("CrashReportClient.exe"));
        assert!(!siege().is_helper("RainbowSix.exe"));
    }

    #[test]
    fn steam_tools_are_not_games() {
        let manifest = AppManifest {
            app_id: SteamAppId::new(228_980),
            name: "Steamworks Common Redistributables".into(),
            install_dir: "Steamworks Shared".into(),
            size_on_disk: 0,
        };
        assert_eq!(InstalledGame::new(Path::new(r"C:\Steam"), manifest), None);
    }

    #[test]
    fn the_folder_wins_over_the_name() {
        let mut catalog = catalog();
        catalog.add(with_files(siege(), &["cs2.exe"]));
        let exe = r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe";
        assert_eq!(owner(&catalog, exe), Some(CS2));
    }
}
