//! The Stapes engine.
//!
//! Runs in the background, recognizes games as they open audio, applies each
//! game's gain before its first sound, measures games nobody measured yet,
//! and restores every original volume when it stops. It shows itself only as
//! a tray icon; the panel is a separate process it starts on demand.
//!
//! Logs go to `%LOCALAPPDATA%Stapeslogsengine.log` (and to the console in
//! debug builds).
//!
//! ```text
//! stapes-engine [--manage <game.exe>]... [--no-steam] [--no-tray] [--data-dir <dir>]
//!               [--measure-seconds 20] [--run-for <seconds>] [--verbose]
//! stapes-engine --list-games
//! stapes-engine --disable-autostart
//! ```

// Release builds run in the background with no console window; debug builds keep one.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod ceiling;
mod events;
mod fast_path;
mod ipc;
mod knowledge;
mod library;
mod measure;
mod orchestrator;
mod shell;
mod steam;
mod view;

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use stapes_audio_win::{Com, DeviceWatcher, SessionWatcher};
use stapes_core::{ExecutableName, Timing};
use stapes_steam::Catalog;
use stapes_store::Store;
use stapes_win::instance;
use stapes_win::tray::Tray;
use tracing_subscriber::fmt::writer::MakeWriterExt;

use crate::events::EngineEvent;
use crate::knowledge::Knowledge;
use crate::orchestrator::Orchestrator;

/// Preference key: start the engine when the player signs in to Windows.
const START_WITH_WINDOWS: &str = "start_with_windows";

/// What this run of the program should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Run the engine.
    Run,
    /// Print the recognized Steam games and exit.
    ListGames,
    /// Remove the Windows startup entry and exit.
    DisableAutostart,
}

/// Command-line settings.
struct Args {
    managed: Vec<ExecutableName>,
    data_dir: Option<PathBuf>,
    measure_for: Duration,
    run_for: Option<Duration>,
    use_steam: bool,
    use_tray: bool,
    mode: Mode,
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
            mode: Mode::Run,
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
                "--list-games" => args.mode = Mode::ListGames,
                "--disable-autostart" => args.mode = Mode::DisableAutostart,
                "--verbose" => args.log_level = "debug",
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(args)
    }

    /// Any testing option: a development run must not register itself to start with Windows.
    fn is_development(&self) -> bool {
        !self.managed.is_empty()
            || self.data_dir.is_some()
            || !self.use_steam
            || self.run_for.is_some()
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
    let data_dir = args.data_dir.clone().unwrap_or_else(default_data_dir);
    init_logging(&data_dir, args.log_level);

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
    let _instance = match instance::acquire(r"LocalStapesEngine") {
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

/// Builds a session watcher over every active output, and takes over the sessions that are
/// already open (games that kept running across an engine restart or an output change).
fn session_watcher_factory(
    knowledge: &Arc<Mutex<Knowledge>>,
    events: &mpsc::Sender<EngineEvent>,
    epoch: Instant,
) -> impl Fn() -> Result<SessionWatcher, String> + use<> {
    let knowledge = Arc::clone(knowledge);
    let events = events.clone();
    move || {
        let watcher = {
            let knowledge = Arc::clone(&knowledge);
            let events = events.clone();
            SessionWatcher::start(move |audio, created_at| {
                fast_path::on_session(&knowledge, &events, audio, created_at, epoch, true);
            })
            .map_err(|e| e.to_string())?
        };
        for audio in watcher.existing_sessions() {
            fast_path::on_session(&knowledge, &events, audio, Instant::now(), epoch, false);
        }
        tracing::info!(devices = watcher.device_count(), "watching audio outputs");
        Ok(watcher)
    }
}

/// Keeps the startup entry in line with the player's preference (on unless they turned it off).
fn sync_autostart(store: &Store) {
    let wanted = store.flag(START_WITH_WINDOWS, true).unwrap_or(true);
    let result = if wanted {
        std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| autostart::enable(&exe).map_err(|e| e.to_string()))
    } else {
        autostart::disable().map_err(|e| e.to_string())
    };
    if let Err(error) = result {
        tracing::warn!(%error, "could not update the Windows startup entry");
    }
}

/// Logs to `data_dir/logs/engine.log`, keeping the previous log once it passes 5 MB.
fn init_logging(data_dir: &Path, level: &str) {
    let builder = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(level))
        .with_target(false)
        .with_ansi(false);
    match open_log(&data_dir.join("logs")) {
        Some(file) => builder
            .with_writer(std::io::stderr.and(Mutex::new(file)))
            .init(),
        None => builder.init(),
    }
}

fn open_log(folder: &Path) -> Option<File> {
    const KEEP_UNDER: u64 = 5 * 1024 * 1024;
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join("engine.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > KEEP_UNDER) {
        let _ = std::fs::rename(&path, folder.join("engine.previous.log"));
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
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
    let epoch = Instant::now();

    std::fs::create_dir_all(data_dir)
        .map_err(|e| format!("cannot create {}: {e}", data_dir.display()))?;
    let store = Store::open(&data_dir.join("stapes.db")).map_err(|e| e.to_string())?;
    if !args.is_development() {
        sync_autostart(&store);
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
    tracing::info!(steam_games = knowledge.catalog_size(), data = %data_dir.display(), "engine starting");
    let knowledge = Arc::new(Mutex::new(knowledge));

    let (events_tx, events_rx) = mpsc::channel();
    let watch_sessions = session_watcher_factory(&knowledge, &events_tx, epoch);
    let sessions = watch_sessions()?;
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
    tracing::info!("watching for games; Ctrl+C stops and restores volumes");

    let ui = ipc::start(&events_tx);
    let tray = if args.use_tray {
        start_tray(data_dir, &events_tx)
    } else {
        None
    };
    Orchestrator::new(store, knowledge, events_tx, epoch, ui, tray)
        .with_session_watcher(sessions, Box::new(watch_sessions))
        .run(&events_rx);
    Ok(())
}
