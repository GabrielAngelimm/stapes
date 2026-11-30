//! The Stapes interface process.
//!
//! A frameless window that shows the tray panel just above the notification
//! area, sized to its content, and hides when it loses focus. It exists only
//! while the player uses it (ADR 0001): the engine starts it on demand, and it
//! exits after a while hidden.
//!
//! The Rust side is a thin bridge: it forwards each line the engine writes on
//! the events pipe to the web view as an `engine` event, and writes commands
//! from the web view to the commands pipe (ADR 0006).

// Release builds are a windowed app; debug builds keep a console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Tauri hands command arguments over by value; the signatures are the framework's contract.
#![allow(clippy::needless_pass_by_value)]

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use stapes_ipc::{COMMANDS_PIPE, EVENTS_PIPE};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewWindow};

/// Gap between the panel and the screen edges, in logical pixels.
const EDGE_GAP: f64 = 12.0;
/// The panel's width, as in the design system.
const PANEL_WIDTH: f64 = 360.0;
/// How long to wait before trying the engine's pipe again.
const RECONNECT_AFTER: Duration = Duration::from_millis(500);

/// The open commands pipe, if connected.
#[derive(Default)]
struct Commands(Mutex<Option<File>>);

/// Sizes the panel to its content, places it above the notification area and shows it.
#[tauri::command]
fn place_panel(window: WebviewWindow, height: f64) -> Result<(), String> {
    window
        .set_size(LogicalSize::new(PANEL_WIDTH, height))
        .map_err(|e| e.to_string())?;

    let monitor = window
        .current_monitor()
        .map_err(|e| e.to_string())?
        .or(window.primary_monitor().map_err(|e| e.to_string())?)
        .ok_or("no monitor to show the panel on")?;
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
    window.set_focus().map_err(|e| e.to_string())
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

/// Ends the interface process (the panel was hidden long enough).
#[tauri::command]
fn quit_interface(app: AppHandle) {
    app.exit(0);
}

/// Forwards every line the engine writes to the web view, reconnecting if the engine restarts.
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

/// Rounds a logical measurement scaled to physical pixels.
#[allow(clippy::cast_possible_truncation)]
fn physical(value: f64) -> i32 {
    // Screen gaps are a few dozen pixels: far inside i32.
    value.round() as i32
}

fn main() {
    let result = tauri::Builder::default()
        // One panel only: a second launch (another tray click while starting, for example)
        // shows the existing panel and exits, instead of fighting it for the engine's pipe.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = app.emit("engine", r#"{"type":"showPanel"}"#);
        }))
        .manage(Commands::default())
        .invoke_handler(tauri::generate_handler![
            place_panel,
            send_to_engine,
            quit_interface
        ])
        .setup(|app| {
            bridge_events(app.handle().clone());
            if app.get_webview_window("flyout").is_none() {
                return Err("the flyout window is missing from tauri.conf.json".into());
            }
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Stapes interface failed to start: {error}");
        std::process::exit(1);
    }
}
