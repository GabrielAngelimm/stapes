//! The Stapes interface process.
//!
//! Two frameless windows above the notification area: the tray panel (sized
//! to its content, hidden when it loses focus) and the launch notice (shown
//! for a few seconds when a game opens, never taking focus from the game).
//! The process exists only while needed (ADR 0001): the engine starts it on
//! demand, and it exits after ten minutes with nothing on screen.
//!
//! The Rust side is a thin bridge: it forwards each line the engine writes on
//! the events pipe to the web views as an `engine` event, and writes commands
//! from the web view to the commands pipe (ADR 0006).

// Release builds are a windowed app; debug builds keep a console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Tauri hands command arguments over by value; the signatures are the framework's contract.
#![allow(clippy::needless_pass_by_value)]

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use stapes_ipc::{COMMANDS_PIPE, EVENTS_PIPE};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewWindow};

/// Gap between a window and the screen edges, in logical pixels.
const EDGE_GAP: f64 = 12.0;
/// Width of the panel and the notice, as in the design system.
const WINDOW_WIDTH: f64 = 360.0;
/// How long to wait before trying the engine's pipe again.
const RECONNECT_AFTER: Duration = Duration::from_millis(500);
/// With nothing on screen for this long, the interface exits and frees its memory.
const IDLE_EXIT_AFTER: Duration = Duration::from_secs(10 * 60);
/// Command-line flag the engine passes when it starts the interface only for a notice.
const NOTICE_FLAG: &str = "--notice";

/// The open commands pipe, if connected.
#[derive(Default)]
struct Commands(Mutex<Option<File>>);

/// Whether this process was started for the panel or only for a launch notice.
#[tauri::command]
fn launch_mode() -> &'static str {
    if std::env::args().any(|arg| arg == NOTICE_FLAG) {
        "notice"
    } else {
        "panel"
    }
}

/// Sizes a window to its content and places it above the notification area.
///
/// The panel is also focused (it hides when it loses focus); the notice is
/// shown without ever taking focus, so a game that is starting keeps it.
#[tauri::command]
fn place_window(window: WebviewWindow, height: f64) -> Result<(), String> {
    window
        .set_size(LogicalSize::new(WINDOW_WIDTH, height))
        .map_err(|e| e.to_string())?;

    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .or(window.primary_monitor().map_err(|e| e.to_string())?)
        .ok_or("no monitor to show the window on")?;
    let area = monitor.work_area();
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let gap = physical(EDGE_GAP * monitor.scale_factor());

    let right = area.position.x + i32::try_from(area.size.width).unwrap_or(i32::MAX);
    let bottom = area.position.y + i32::try_from(area.size.height).unwrap_or(i32::MAX);
    let width = i32::try_from(size.width).unwrap_or(0);
    let height = i32::try_from(size.height).unwrap_or(0);
    window
        .set_position(PhysicalPosition::new(
            right - width - gap,
            bottom - height - gap,
        ))
        .map_err(|e| e.to_string())?;
    window.show().map_err(|e| e.to_string())?;
    if window.label() == "flyout" {
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Sends one JSON command line to the engine, connecting first if needed.
#[tauri::command]
fn send_to_engine(commands: State<'_, Commands>, message: String) -> Result<(), String> {
    let mut pipe = commands.0.lock().map_err(|e| e.to_string())?;
    for _ in 0..2 {
        if pipe.is_none() {
            *pipe = OpenOptions::new().write(true).open(COMMANDS_PIPE).ok();
        }
        let Some(file) = pipe.as_mut() else {
            return Err("the Stapes engine is not running".to_owned());
        };
        if file
            .write_all(message.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .and_then(|()| file.flush())
            .is_ok()
        {
            return Ok(());
        }
        // The engine restarted: reconnect once and retry.
        *pipe = None;
    }
    Err("lost the connection to the Stapes engine".to_owned())
}

/// Forwards every line the engine writes to the web views, reconnecting if the engine restarts.
fn bridge_events(app: AppHandle) {
    thread::spawn(move || {
        loop {
            if let Ok(pipe) = File::open(EVENTS_PIPE) {
                for line in BufReader::new(pipe).lines() {
                    let Ok(line) = line else { break };
                    if app.emit("engine", line).is_err() {
                        return;
                    }
                }
                let _ = app.emit("engine-lost", ());
            }
            // Wait after a lost connection too, not only after a failed one: reconnecting
            // instantly in a loop would spin the CPU if the engine keeps closing the pipe.
            thread::sleep(RECONNECT_AFTER);
        }
    });
}

/// Exits once no window has been visible for [`IDLE_EXIT_AFTER`].
fn exit_when_idle(app: AppHandle) {
    thread::spawn(move || {
        let mut hidden_since = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(15));
            let anything_visible = app
                .webview_windows()
                .values()
                .any(|window| window.is_visible().unwrap_or(false));
            if anything_visible {
                hidden_since = Instant::now();
            } else if hidden_since.elapsed() >= IDLE_EXIT_AFTER {
                app.exit(0);
                return;
            }
        }
    });
}

/// Rounds a logical measurement scaled to physical pixels.
#[allow(clippy::cast_possible_truncation)]
fn physical(value: f64) -> i32 {
    // Screen gaps are a few dozen pixels: far inside i32.
    value.round() as i32
}

fn main() {
    let result = tauri::Builder::default()
        // One interface only: a second launch shows the existing panel and exits, instead of
        // fighting it for the engine's pipe. A second launch for a notice does nothing: the
        // notice reaches the running interface through the pipe.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !args.iter().any(|arg| arg == NOTICE_FLAG) {
                let _ = app.emit("engine", r#"{"type":"showPanel"}"#);
            }
        }))
        .manage(Commands::default())
        .invoke_handler(tauri::generate_handler![
            launch_mode,
            place_window,
            send_to_engine
        ])
        .setup(|app| {
            for label in ["flyout", "notice"] {
                if app.get_webview_window(label).is_none() {
                    return Err(
                        format!("the {label} window is missing from tauri.conf.json").into(),
                    );
                }
            }
            bridge_events(app.handle().clone());
            exit_when_idle(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Stapes interface failed to start: {error}");
        std::process::exit(1);
    }
}
