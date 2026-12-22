//! The Stapes engine.
//!
//! Runs in the background, recognizes games as they open audio, applies each
//! game's gain before its first sound, measures the ones it does not know yet,
//! and gives every volume back when it stops. It shows itself only as a tray
//! icon; the interface is a separate program it starts on demand.
//!
//! Logs go to `%LOCALAPPDATA%\Stapes\logs\engine.log` (and to the console in
//! debug builds).
//!
//! ```text
//! stapes-engine [--background] [--verbose]
//! stapes-engine [--manage <game.exe>]... [--no-steam] [--no-tray] [--data-dir <dir>]
//!               [--measure-seconds 20] [--run-for <seconds>] [--verbose]
//! stapes-engine --list-games
//! ```

// Release builds run in the background with no console window; debug builds keep one.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod artwork;
mod audio;
mod autostart;
mod ceiling;
mod events;
mod fast_path;
mod ipc;
mod knowledge;
mod library;
mod listener;
mod live_meter;
mod logging;
mod measure;
mod mixers;
mod orchestrator;
mod outputs;
mod records;
mod settings;
mod shell;
mod slider;
mod steam;
#[cfg(test)]
mod temp_dir;
mod tracked;
mod view;

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioError, Com};
use stapes_core::Timing;
use stapes_steam::Catalog;
use stapes_store::{Store, StoreError};
use stapes_win::instance::{self, InstanceGuard};
use stapes_win::tray::{self, Tray};
use stapes_win::{memory, priority};

use crate::args::{Args, Mode};
use crate::artwork::Artwork;
use crate::events::EngineEvent;
use crate::fast_path::{FastPath, RunningGame};
use crate::knowledge::{Knowledge, SharedKnowledge};
use crate::orchestrator::{Orchestrator, Parts};
use crate::outputs::Outputs;
use crate::records::Records;
use crate::settings::Switch;
use crate::shell::{Launcher, View};
use crate::steam::{CatalogReader, Steam, SteamError};

/// What a build made on GitHub was made from.
const COMMIT: Option<&str> = option_env!("GITHUB_SHA");

/// Held by the engine that is running in this Windows session.
const INSTANCE: &str = r"Local\StapesEngine";
/// How long to wait for one that is on its way out: it takes a few seconds to bring the open
/// games back to their volumes.
const LEAVES_IN: Duration = Duration::from_secs(10);
/// How often to ask whether it is gone.
const ASK_EVERY: Duration = Duration::from_millis(100);

/// What the engine keeps in memory even after hours with nothing to do.
const RESIDENT_AT_LEAST: usize = 8 << 20;
const RESIDENT_UP_TO: usize = 64 << 20;

/// Why the engine could not do what it was started for.
#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error("could not tell whether another engine is running: {0}")]
    Instance(#[source] io::Error),
    #[error("could not open the database: {0}")]
    Store(#[from] StoreError),
    #[error("Windows audio is not available: {0}")]
    Audio(#[from] AudioError),
    #[error(transparent)]
    Steam(#[from] SteamError),
}

fn main() -> ExitCode {
    let args = match Args::parse(env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let data_dir = args.data_dir.clone().unwrap_or_else(default_data_dir);
    logging::init(&data_dir, args.log_level);
    let done = match args.mode {
        Mode::Run => run(args, &data_dir),
        Mode::ListGames => list_games(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// `%LOCALAPPDATA%\Stapes`, where the database and logs live.
fn default_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join("Stapes")
}

/// Logs every Steam game the engine would recognize, without touching any volume.
fn list_games() -> Result<(), StartError> {
    let catalog = Steam::find().catalog()?;
    for game in catalog.games() {
        tracing::info!(app_id = %game.app_id, name = %game.name, folder = %game.folder.display(), "game");
    }
    tracing::info!(games = catalog.games().len(), "Steam games recognized");
    Ok(())
}

/// Runs the engine until it is told to stop, unless one is running already.
fn run(args: Args, data_dir: &Path) -> Result<(), StartError> {
    let interface = Launcher::new(data_dir);
    let Some(_instance) = become_the_engine()? else {
        tracing::info!("Stapes is already running");
        if args.shows_itself() {
            let _ = interface.open(View::Main).join();
        }
        return Ok(());
    };
    // Neither a test nor a debug build is what should start with Windows.
    let is_development = args.is_test() || cfg!(debug_assertions);
    let shows_itself = args.shows_itself();
    let _com = Com::init_mta()?;
    if let Err(error) = memory::keep_resident(RESIDENT_AT_LEAST, RESIDENT_UP_TO) {
        tracing::warn!(%error, "after a long idle, the first gain may take longer");
    }
    if let Err(error) = priority::go_first() {
        tracing::warn!(%error, "with the processor busy, the first gain may take longer");
    }

    // Without the folder there is no database either, and that is what gets told.
    let _ = fs::create_dir_all(data_dir);
    let (store, trouble) = Store::open(&data_dir.join("stapes.db"))?;
    if let Some(trouble) = &trouble {
        tracing::error!("{trouble}");
    }
    if !is_development {
        settle_startup_entry(&store, trouble.is_some());
    }

    let steam = Steam::find();
    let artwork = Artwork::new(steam.artwork());
    let steam = args.use_steam.then_some(steam);
    // Enough to recognize a game by its folder. The executables take longer, and are read later.
    let catalog = match steam.as_ref().map(Steam::catalog) {
        Some(Ok(catalog)) => catalog,
        Some(Err(error)) => {
            tracing::warn!(%error, "no Steam library; no game will be recognized until there is one");
            Catalog::default()
        }
        None => Catalog::default(),
    };
    let timing = Timing {
        measure_for: args.measure_for,
        ..Timing::default()
    };
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        commit = COMMIT.unwrap_or("local"),
        steam_games = catalog.games().len(),
        "engine starting"
    );
    let knowledge = Knowledge::load(&store, catalog, args.managed, timing)?;
    let knowledge = SharedKnowledge::new(knowledge);

    let (events, received) = mpsc::channel();
    let running_game: Option<RunningGame> = steam.is_some().then_some(Steam::running_game);
    let fast_path = FastPath::new(knowledge.clone(), events.clone(), running_game);
    let outputs = Outputs::bringing_games_to(fast_path, events.clone());
    stop_when_asked(&events, args.run_for);
    let ui = ipc::start(&events);
    let tray = args.use_tray.then(|| show_tray(&events)).flatten();
    if shows_itself {
        interface.open(View::Main);
    }
    let parts = Parts {
        records: Records { store, knowledge },
        outputs,
        catalog_reader: CatalogReader::new(steam, events.clone()),
        artwork,
        interface,
        ui,
        tray,
        events,
        is_development,
    };
    Orchestrator::new(parts).run(&received);
    Ok(())
}

/// Makes the Windows startup entry what the player chose. If that was lost with the database,
/// the entry itself still tells.
fn settle_startup_entry(store: &Store, is_choice_lost: bool) {
    let switch = Switch::StartWithWindows;
    if is_choice_lost {
        records::report("a preference", switch.turn(store, autostart::is_on()));
    } else if let Err(error) = autostart::set(switch.is_on(store)) {
        tracing::warn!(%error, "could not update the Windows startup entry");
    }
}

/// Makes this the one engine of the Windows session, or returns `None` if there is one.
fn become_the_engine() -> Result<Option<InstanceGuard>, StartError> {
    let give_up_at = Instant::now() + LEAVES_IN;
    loop {
        let guard = instance::acquire(INSTANCE).map_err(StartError::Instance)?;
        // One without its tray icon has just started, or is on its way out.
        if guard.is_some() || tray::is_present() || Instant::now() >= give_up_at {
            return Ok(guard);
        }
        thread::sleep(ASK_EVERY);
    }
}

/// Stops the engine on Ctrl+C, and after `run_for` in a test run.
fn stop_when_asked(events: &Sender<EngineEvent>, run_for: Option<Duration>) {
    let on_ctrl_c = events.clone();
    let handler = ctrlc::set_handler(move || {
        let _ = on_ctrl_c.send(EngineEvent::Shutdown);
    });
    if let Err(error) = handler {
        tracing::warn!(%error, "Ctrl+C will not give the volumes back");
    }
    if let Some(run_for) = run_for {
        let events = events.clone();
        thread::spawn(move || {
            thread::sleep(run_for);
            let _ = events.send(EngineEvent::Shutdown);
        });
    }
}

/// Shows the tray icon. The engine goes on without it if Windows refuses.
fn show_tray(events: &Sender<EngineEvent>) -> Option<Tray> {
    let events = events.clone();
    Tray::spawn(shell::TRAY_ICONS, move |event| {
        let _ = events.send(EngineEvent::Tray(event));
    })
    .inspect_err(|error| tracing::warn!(%error, "no tray icon"))
    .ok()
}
