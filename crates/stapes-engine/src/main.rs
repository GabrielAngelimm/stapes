//! The Stapes engine.
//!
//! Runs in the background, recognizes games as they open audio, applies each
//! game's gain before its first sound, measures games nobody measured yet,
//! and restores every original volume when it stops. Phase 1 has no
//! interface: it is driven by its log.
//!
//! ```text
//! stapes-engine [--manage <game.exe>]... [--no-steam] [--no-tray] [--data-dir <dir>]
//!               [--measure-seconds 20] [--run-for <seconds>] [--verbose]
//! stapes-engine --list-games
//! ```

mod events;
mod fast_path;
mod ipc;
mod knowledge;
mod measure;
mod orchestrator;
mod shell;
mod steam;
mod view;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use stapes_audio_win::{Com, SessionWatcher};
use stapes_core::{ExecutableName, Timing};
use stapes_steam::Catalog;
use stapes_store::Store;
use stapes_win::tray::Tray;

use crate::events::EngineEvent;
use crate::knowledge::Knowledge;
use crate::orchestrator::Orchestrator;

/// Command-line settings.
struct Args {
    managed: Vec<ExecutableName>,
    data_dir: Option<PathBuf>,
    measure_for: Duration,
    run_for: Option<Duration>,
    use_steam: bool,
    use_tray: bool,
    list_games: bool,
    log_level: &'static str,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = Self {
            managed: Vec::new(),
            data_dir: None,
            measure_for: Timing::default().measure_for,
            run_for: None,
            use_steam: true,
            use_tray: true,
            list_games: false,
            log_level: "info",
        };
        let mut raw = std::env::args().skip(1);
        while let Some(arg) = raw.next() {
            let mut value = |name: &str| raw.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "--manage" => {
                    let exe = value("--manage")?;
                    args.managed.push(
                        ExecutableName::from_path(&exe)
                            .ok_or(format!("not an executable: {exe}"))?,
                    );
                }
                "--data-dir" => args.data_dir = Some(value("--data-dir")?.into()),
                "--measure-seconds" => {
                    args.measure_for = Duration::from_secs(seconds(&value("--measure-seconds")?)?);
                }
                "--run-for" => {
                    args.run_for = Some(Duration::from_secs(seconds(&value("--run-for")?)?));
                }
                "--no-steam" => args.use_steam = false,
                "--no-tray" => args.use_tray = false,
                "--list-games" => args.list_games = true,
                "--verbose" => args.log_level = "debug",
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(args)
    }
}

fn seconds(text: &str) -> Result<u64, String> {
    text.parse()
        .map_err(|_| format!("not a number of seconds: {text}"))
}

/// `%LOCALAPPDATA%\Stapes`, where the database and logs live.
fn default_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .join("Stapes")
}

fn main() -> ExitCode {
    let args = match Args::parse() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let level = args.log_level;
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(level))
        .with_target(false)
        .init();

    if args.list_games {
        return list_games();
    }
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            tracing::error!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Shows the tray icon. The engine keeps working without it if the shell refuses.
fn start_tray(data_dir: &std::path::Path, events: &mpsc::Sender<EngineEvent>) -> Option<Tray> {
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

fn run(args: Args) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let epoch = Instant::now();

    let data_dir = args.data_dir.unwrap_or_else(default_data_dir);
    std::fs::create_dir_all(&data_dir)
        .map_err(|e| format!("cannot create {}: {e}", data_dir.display()))?;
    let store = Store::open(&data_dir.join("stapes.db")).map_err(|e| e.to_string())?;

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
    tracing::info!(steam_games = knowledge.catalog_size(), data = %data_dir.display(), "engine starting");
    let knowledge = Arc::new(Mutex::new(knowledge));

    let (events_tx, events_rx) = mpsc::channel();
    let watcher = {
        let knowledge = Arc::clone(&knowledge);
        let events = events_tx.clone();
        SessionWatcher::start(move |audio, created_at| {
            fast_path::on_session(&knowledge, &events, audio, created_at, epoch);
        })
        .map_err(|e| e.to_string())?
    };
    // Games that were already running (for example after a restart) are taken back over.
    for audio in watcher.existing_sessions() {
        fast_path::on_session(&knowledge, &events_tx, audio, Instant::now(), epoch);
    }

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
    tracing::info!(
        devices = watcher.device_count(),
        "watching for games; Ctrl+C stops and restores volumes"
    );

    let ui = ipc::start(&events_tx);
    let tray = if args.use_tray {
        start_tray(&data_dir, &events_tx)
    } else {
        None
    };
    Orchestrator::new(store, knowledge, events_tx, epoch, ui, tray).run(&events_rx);
    drop(watcher);
    Ok(())
}
