//! The player's Steam library, on disk.

use std::cmp::Reverse;
use std::error::Error;
use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Instant;

use stapes_core::SteamAppId;
use stapes_steam::{
    AppManifest, Catalog, InstalledGame, LibraryError, is_executable, is_manifest, library_folders,
    library_of,
};

use crate::events::EngineEvent;

/// Where Steam keeps its settings for this user.
const STEAM_KEY: &str = r"Software\Valve\Steam";
/// Where Steam installs itself when the registry says nothing.
const DEFAULT_FOLDER: &str = r"C:\Program Files (x86)\Steam";

/// How deep to look for executables inside a game's folder. Deep enough for
/// layouts like Counter-Strike 2's `game\bin\win64\cs2.exe`.
const EXECUTABLE_DEPTH: usize = 4;

/// Why the Steam library could not be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SteamError {
    /// The list of libraries could not be read.
    #[error("could not read {}: {source}", path.display())]
    Read {
        /// The file that failed.
        path: PathBuf,
        /// The I/O error.
        #[source]
        source: io::Error,
    },
    /// The list of libraries makes no sense.
    #[error("invalid library list: {0}")]
    Library(#[from] LibraryError),
}

/// The Steam installed on this PC.
#[derive(Debug, Clone)]
pub(crate) struct Steam {
    folder: PathBuf,
}

impl Steam {
    /// Where the registry says it is, or else where it usually is.
    pub(crate) fn find() -> Self {
        let folder = windows_registry::CURRENT_USER
            .open(STEAM_KEY)
            .and_then(|key| key.get_string("SteamPath"))
            .unwrap_or_else(|_| DEFAULT_FOLDER.to_owned());
        Self::at(folder.into())
    }

    pub(crate) const fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Where it keeps the images of the games in its library.
    pub(crate) fn artwork(&self) -> PathBuf {
        self.folder.join("appcache").join("librarycache")
    }

    /// The installed games, as their manifests describe them. Quick: it opens no game's folder.
    pub(crate) fn catalog(&self) -> Result<Catalog, SteamError> {
        let path = self.folder.join("steamapps").join("libraryfolders.vdf");
        let libraries = match fs::read_to_string(&path) {
            Ok(contents) => library_folders(&contents)?,
            Err(source) => return Err(SteamError::Read { path, source }),
        };
        let games = libraries.iter().flat_map(|library| {
            manifests_in(library).filter_map(|manifest| described_by(&manifest, library))
        });
        // Steam may leave behind the manifest of a game that moved to another library.
        Ok(Catalog::new(games.filter(|game| game.folder.is_dir())))
    }

    /// Like [`catalog`](Self::catalog), and with the executables each game has. It only looks
    /// inside the games that are new or changed since `known` was read.
    pub(crate) fn full_catalog(&self, known: &Catalog) -> Result<Catalog, SteamError> {
        let started = Instant::now();
        let catalog = self.catalog()?;
        let catalog = Catalog::new(catalog.games().iter().map(|game| {
            let unchanged = known.get(game.app_id).filter(|known| {
                known.folder == game.folder
                    && known.size_on_disk == game.size_on_disk
                    && !known.executables().is_empty()
            });
            let executables = unchanged.map_or_else(
                || executables_in(&game.folder),
                |known| known.executables().to_vec(),
            );
            game.clone().with_files(executables)
        }));
        tracing::info!(
            games = catalog.games().len(),
            ms = started.elapsed().as_millis(),
            "Steam library read"
        );
        Ok(catalog)
    }

    /// The game Steam says is open, if any.
    pub(crate) fn running_game() -> Option<SteamAppId> {
        let id = windows_registry::CURRENT_USER
            .open(STEAM_KEY)
            .and_then(|key| key.get_u32("RunningAppID"))
            .ok()?;
        (id != 0).then(|| SteamAppId::new(id))
    }
}

/// The game an executable belongs to, straight from the library it is in.
///
/// The game is opening right now, so it reads no more than it has to: the one just installed is
/// among the last Steam wrote about.
pub(crate) fn installed_game_at(executable: &Path) -> Option<InstalledGame> {
    let library = library_of(executable)?;
    let mut manifests: Vec<_> = manifests_in(library).collect();
    manifests.sort_by_cached_key(|manifest| {
        let written = manifest.metadata().and_then(|file| file.modified());
        Reverse(written.ok())
    });
    manifests
        .iter()
        .filter_map(|manifest| described_by(manifest, library))
        .find(|game| game.contains(executable))
}

/// The manifests of the games in a library. None if it is on a drive that is not plugged in.
fn manifests_in(library: &Path) -> impl Iterator<Item = DirEntry> {
    entries(&library.join("steamapps"))
        .filter(|entry| is_manifest(&entry.file_name().to_string_lossy()))
}

/// The game a manifest is about, unless it cannot be read: one broken game must not hide the
/// rest.
fn described_by(manifest: &DirEntry, library: &Path) -> Option<InstalledGame> {
    let skipping = |error: &dyn Error| {
        let manifest = manifest.file_name();
        tracing::warn!(manifest = %manifest.display(), %error, "skipping a game");
    };
    let contents = fs::read_to_string(manifest.path()).inspect_err(|error| skipping(error));
    let manifest = AppManifest::parse(&contents.ok()?).inspect_err(|error| skipping(error));
    InstalledGame::new(library, manifest.ok()?)
}

/// The names of the executables in a game's folder and the folders inside it.
fn executables_in(folder: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut folders = vec![(folder.to_owned(), EXECUTABLE_DEPTH)];
    while let Some((folder, depth)) = folders.pop() {
        for entry in entries(&folder) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if depth > 1 {
                    folders.push((entry.path(), depth - 1));
                }
            } else if is_executable(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// What is in a folder: nothing, if it cannot be read.
fn entries(folder: &Path) -> impl Iterator<Item = DirEntry> + use<> {
    fs::read_dir(folder).into_iter().flatten().flatten()
}

/// Reads the library on a thread of its own, one time after another, and delivers it as
/// [`EngineEvent::CatalogRead`].
pub(crate) struct CatalogReader {
    steam: Option<Steam>,
    events: Sender<EngineEvent>,
    is_reading: bool,
    /// Whether something changed since the current read started.
    is_outdated: bool,
}

impl CatalogReader {
    /// With no Steam, it never delivers anything.
    pub(crate) const fn new(steam: Option<Steam>, events: Sender<EngineEvent>) -> Self {
        Self {
            steam,
            events,
            is_reading: false,
            is_outdated: false,
        }
    }

    /// Starts reading the library, knowing what it had before.
    pub(crate) fn read(&mut self, known: Catalog) {
        let Some(steam) = self.steam.clone() else {
            return;
        };
        if self.is_reading {
            self.is_outdated = true;
            return;
        }
        self.is_reading = true;
        let events = self.events.clone();
        thread::spawn(move || {
            let catalog = steam
                .full_catalog(&known)
                .inspect_err(|error| tracing::warn!(%error, "could not read the Steam library"))
                .ok();
            let _ = events.send(EngineEvent::CatalogRead(catalog));
        });
    }

    /// Call it with each delivery. Returns whether the library has to be read again.
    pub(crate) fn delivered(&mut self) -> bool {
        self.is_reading = false;
        std::mem::take(&mut self.is_outdated)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::temp_dir::TempDir;

    const HADES: SteamAppId = SteamAppId::new(1_145_360);
    const CELESTE: SteamAppId = SteamAppId::new(504_230);

    /// A Steam folder that is its own only library.
    pub(crate) fn steam_in(folder: &TempDir) -> Steam {
        steam_with(folder, &[folder])
    }

    /// A Steam folder with these libraries.
    fn steam_with(folder: &TempDir, libraries: &[&TempDir]) -> Steam {
        let list = libraries.iter().enumerate().map(|(index, library)| {
            let path = library.path().to_string_lossy().replace('\\', r"\\");
            format!(r#""{index}" {{ "path" "{path}" }}"#)
        });
        folder.write(
            r"steamapps\libraryfolders.vdf",
            &format!(
                r#""libraryfolders" {{ {} }}"#,
                list.collect::<Vec<_>>().join(" ")
            ),
        );
        Steam::at(folder.path().to_owned())
    }

    /// Installs a game with one executable, deep inside its folder. Returns where that is.
    pub(crate) fn install(folder: &TempDir, app_id: SteamAppId, name: &str) -> PathBuf {
        folder.write(
            &format!(r"steamapps\appmanifest_{app_id}.acf"),
            &format!(
                r#""AppState" {{ "appid" "{app_id}" "name" "{name}" "installdir" "{name}" }}"#
            ),
        );
        folder.write(&format!(r"steamapps\common\{name}\bin\x64\{name}.exe"), "")
    }

    fn names(catalog: &Catalog) -> Vec<&str> {
        let mut names: Vec<_> = catalog.games().iter().map(|g| g.name.as_str()).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn lists_what_is_installed_and_skips_what_is_broken() {
        let folder = TempDir::new("steam-list");
        let steam = steam_in(&folder);
        install(&folder, HADES, "Hades");
        install(&folder, CELESTE, "Celeste");
        folder.write(r"steamapps\appmanifest_1.acf", "half a fi");
        assert_eq!(names(&steam.catalog().unwrap()), ["Celeste", "Hades"]);
    }

    #[test]
    fn the_full_catalog_knows_a_game_by_its_executable_too() {
        let folder = TempDir::new("steam-full");
        let steam = steam_in(&folder);
        install(&folder, HADES, "Hades");
        let copy = Path::new(r"C:\Users\player\AppData\Local\Hades.exe");
        let quick = steam.catalog().unwrap();
        assert!(quick.owner_of(copy, || None).is_none());

        let full = steam.full_catalog(&quick).unwrap();
        assert_eq!(full.owner_of(copy, || None).unwrap().app_id, HADES);
        // Nothing changed, so nothing is looked into again.
        fs::remove_dir_all(folder.path().join(r"steamapps\common\Hades\bin")).unwrap();
        assert_eq!(steam.full_catalog(&full).unwrap(), full);
    }

    #[test]
    fn a_game_that_moved_is_found_where_it_is_now() {
        let (old, new) = (TempDir::new("steam-moved"), TempDir::new("steam-moved-to"));
        let steam = steam_with(&old, &[&old, &new]);
        install(&old, HADES, "Hades");
        install(&new, HADES, "Hades");
        // The manifest stays behind.
        fs::remove_dir_all(old.path().join(r"steamapps\common")).unwrap();
        let catalog = steam.catalog().unwrap();
        assert!(catalog.get(HADES).unwrap().folder.starts_with(new.path()));
    }

    #[test]
    fn a_game_is_found_from_its_executable_alone() {
        let folder = TempDir::new("steam-lone");
        steam_in(&folder);
        let hades = install(&folder, HADES, "Hades");
        install(&folder, CELESTE, "Celeste");
        assert_eq!(installed_game_at(&hades).unwrap().name, "Hades");
        assert!(installed_game_at(Path::new(r"C:\Windows\explorer.exe")).is_none());
    }

    #[test]
    fn a_pc_without_steam_is_told_apart_from_an_empty_library() {
        let folder = TempDir::new("steam-none");
        let missing = Steam::at(folder.path().join("nowhere"));
        assert!(matches!(missing.catalog(), Err(SteamError::Read { .. })));
        assert!(steam_in(&folder).catalog().unwrap().games().is_empty());
    }

    #[test]
    fn a_change_during_a_read_asks_for_another() {
        let folder = TempDir::new("steam-reader");
        let steam = steam_in(&folder);
        install(&folder, HADES, "Hades");
        let (events, delivered) = mpsc::channel();
        let mut reader = CatalogReader::new(Some(steam), events);
        reader.read(Catalog::default());
        reader.read(Catalog::default());
        let Ok(EngineEvent::CatalogRead(Some(catalog))) = delivered.recv() else {
            panic!("no catalog");
        };
        assert_eq!(names(&catalog), ["Hades"]);
        assert!(reader.delivered());
        assert!(!reader.delivered());
        assert!(delivered.try_recv().is_err());
    }
}
