//! The Stapes engine.
//!
//! Runs in the background, recognizes games as they open audio, applies each
//! game's gain before its first sound, measures games nobody measured yet,
//! and restores every original volume when it stops. It shows itself only as
//! a tray icon; the panel is a separate process it starts on demand.
//!
//! Logs go to `%LOCALAPPDATA%\Stapes\logs\engine.log` (and to the console in
//! debug builds).
//!
//! ```text
//! stapes-engine [--background] [--verbose]
//! stapes-engine [--manage <game.exe>]... [--no-steam] [--no-tray] [--data-dir <dir>]
//!               [--measure-seconds 20] [--run-for <seconds>] [--verbose]
//! stapes-engine --list-games
//! stapes-engine --disable-autostart
//! ```

// Release builds run in the background with no console window; debug builds keep one.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod artwork;
mod autostart;
mod ceiling;
mod events;
mod fast_path;
mod ipc;
mod knowledge;
mod library;
mod logging;
mod measure;
mod orchestrator;
mod settings;
mod shell;
mod slider;
mod steam;
mod tracked;
mod view;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use stapes_audio_win::{Com, DeviceWatcher, SessionWatcher};
use stapes_core::Timing;
use stapes_steam::Catalog;
use stapes_store::Store;
use stapes_win::instance;
use stapes_win::tray::Tray;

use crate::args::{Args, Mode};
use crate::events::EngineEvent;
use crate::knowledge::Knowledge;
use crate::orchestrator::{Orchestrator, Outputs, WatchOutputs};

/// `%LOCALAPPDATA%\Stapes`, where the database and logs live.
fn default_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join("Stapes")
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let data_dir = args.data_dir.clone().unwrap_or_else(default_data_dir);
    logging::init(&data_dir, args.log_level);

    if args.mode == Mode::ListGames {
        return list_games();
    }
    if args.mode == Mode::DisableAutostart {
        return match autostart::disable() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                tracing::error!(%error, "could not remove the startup entry");
                ExitCode::FAILURE
            }
        };
    }
    // One engine per Windows session. Starting it again (from the Start menu, say) just
    // opens the main window of the one already running.
    let _instance = match instance::acquire(r"Local\StapesEngine") {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            tracing::info!("engine already running; opening its main window");
            shell::launch_interface_for_main();
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            tracing::error!(%error, "could not check for another running engine");
            return ExitCode::FAILURE;
        }
    };
    match run(args, &data_dir) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// How to watch every active output and take over the sessions already open on them (games
/// that kept running across an engine restart or an output change).
fn watch_outputs(
    knowledge: &Arc<Mutex<Knowledge>>,
    events: &mpsc::Sender<EngineEvent>,
) -> WatchOutputs {
    let knowledge = Arc::clone(knowledge);
    let events = events.clone();
    Box::new(move || {
        let watcher = {
            let knowledge = Arc::clone(&knowledge);
            let events = events.clone();
            SessionWatcher::start(move |audio, created_at| {
                fast_path::on_session(&knowledge, &events, audio, created_at, true);
            })
            .map_err(|e| e.to_string())?
        };
        for audio in watcher.existing_sessions() {
            fast_path::on_session(&knowledge, &events, audio, Instant::now(), false);
        }
        tracing::info!(devices = watcher.device_count(), "watching audio outputs");
        Ok(watcher)
    })
}

/// Shows the tray icon. The engine keeps working without it if the shell refuses.
fn start_tray(data_dir: &Path, events: &mpsc::Sender<EngineEvent>) -> Option<Tray> {
    let icons = match shell::tray_icons(data_dir) {
        Ok(icons) => icons,
        Err(error) => {
            tracing::warn!(%error, "could not prepare the tray icons");
            return None;
        }
    };
    let events = events.clone();
    match Tray::spawn(icons, move |event| {
        let _ = events.send(EngineEvent::Tray(event));
    }) {
        Ok(tray) => Some(tray),
        Err(error) => {
            tracing::warn!(%error, "tray icon unavailable");
            None
        }
    }
}

/// The Steam catalog, or an empty one (with a warning) if Steam is not installed.
fn load_catalog() -> Catalog {
    steam::load_catalog().unwrap_or_else(|error| {
        tracing::warn!(%error, "Steam library not found; only --manage executables will be recognized");
        Catalog::default()
    })
}

/// Logs every Steam game the engine would recognize, without touching any volume.
fn list_games() -> ExitCode {
    let catalog = load_catalog();
    for entry in catalog.entries() {
        tracing::info!(app_id = %entry.app_id, name = %entry.name, folder = %entry.install_path.display(), "game");
    }
    tracing::info!(games = catalog.entries().len(), "Steam games recognized");
    ExitCode::SUCCESS
}

fn run(args: Args, data_dir: &Path) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;

    std::fs::create_dir_all(data_dir)
        .map_err(|e| format!("cannot create {}: {e}", data_dir.display()))?;
    let store = Store::open(&data_dir.join("stapes.db")).map_err(|e| e.to_string())?;
    let is_development = args.is_development();
    if !is_development {
        autostart::sync(&store);
    }

    let catalog = if args.use_steam {
        load_catalog()
    } else {
        Catalog::default()
    };
    let timing = Timing {
        measure_for: args.measure_for,
        ..Timing::default()
    };
    let knowledge =
        Knowledge::load(&store, catalog, args.managed, timing).map_err(|e| e.to_string())?;
    tracing::info!(steam_games = knowledge.installed().len(), data = %data_dir.display(), "engine starting");
    let knowledge = Arc::new(Mutex::new(knowledge));

    let (events_tx, events_rx) = mpsc::channel();
    let outputs = Outputs::watch(watch_outputs(&knowledge, &events_tx))?;
    // Outputs that appear later (a headset plugged in after sign-in) trigger a rescan.
    let _devices = {
        let events = events_tx.clone();
        DeviceWatcher::start(move || {
            let _ = events.send(EngineEvent::DevicesChanged);
        })
        .map_err(|error| tracing::warn!(%error, "output changes will not be noticed"))
        .ok()
    };

    {
        let events = events_tx.clone();
        ctrlc::set_handler(move || {
            let _ = events.send(EngineEvent::Shutdown);
        })
        .map_err(|e| e.to_string())?;
    }
    if let Some(run_for) = args.run_for {
        let events = events_tx.clone();
        thread::spawn(move || {
            thread::sleep(run_for);
            let _ = events.send(EngineEvent::Shutdown);
        });
    }
    tracing::info!("watching for games; Ctrl+C stops and gives the volumes back");

    let ui = ipc::start(&events_tx);
    let tray = if args.use_tray {
        start_tray(data_dir, &events_tx)
    } else {
        None
    };
    if !args.in_background && !is_development {
        // The player opened Stapes, so they get to see it, and not only a new icon in the tray.
        shell::launch_interface_for_main();
    }
    Orchestrator::new(store, knowledge, events_tx, outputs, ui, tray).run(&events_rx);
    Ok(())
}
