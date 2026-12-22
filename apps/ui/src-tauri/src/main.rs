//! The Stapes interface process.
//!
//! Two frameless windows above the notification area: the tray panel (sized
//! to its content, hidden when it loses focus) and the launch notice (shown
//! for a few seconds when a game opens, never taking focus from the game).
//! And the main window, with the library and settings, which closes for good
//! when the player closes it.
//!
//! The process exists only while needed (ADR 0001): the engine starts it on
//! demand, and it exits after ten minutes with nothing on screen, or when the
//! engine is gone.
//!
//! This side is a thin bridge: [`link`] carries messages between the engine
//! and the web views, [`windows`] puts the windows on screen, and
//! [`placement`] remembers where the main one was. What they show is in
//! `apps/ui/src`.

// Release builds are a windowed app; debug builds keep a console for logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Tauri hands command arguments over by value; the signatures are the framework's contract.
#![allow(clippy::needless_pass_by_value)]

mod art;
mod link;
mod placement;
mod size;
mod windows;

use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use crate::art::AllowedArt;
use crate::link::EngineLink;
use crate::windows::{AskedPlace, FLYOUT, MAIN, NOTICE};

/// With nothing on screen for this long, the interface exits and frees its memory.
const IDLE_EXIT_AFTER: Duration = Duration::from_secs(10 * 60);
/// How often to check whether anything is on screen.
const CHECK_IDLE_EVERY: Duration = Duration::from_secs(15);
/// Command-line flag the engine passes when it starts the interface only for a notice.
const NOTICE_FLAG: &str = "--notice";
/// Command-line flag for starting the interface on its main window.
const MAIN_FLAG: &str = "--main";

/// Which window the command line asks for: the panel, unless a flag says otherwise.
fn requested_window(args: impl IntoIterator<Item = String>) -> &'static str {
    args.into_iter()
        .find_map(|arg| match arg.as_str() {
            NOTICE_FLAG => Some(NOTICE),
            MAIN_FLAG => Some(MAIN),
            _ => None,
        })
        .unwrap_or(FLYOUT)
}

/// Opens, in the browser, the page where a problem is told, with this version filled in already.
#[tauri::command]
fn report_problem() -> Result<(), String> {
    const PAGE: &str = concat!(
        env!("CARGO_PKG_REPOSITORY"),
        "/issues/new?template=problema.yml&version=",
        env!("CARGO_PKG_VERSION")
    );
    stapes_win::open_page(PAGE).map_err(|e| e.to_string())
}

/// Exits once no window has been visible for [`IDLE_EXIT_AFTER`].
fn exit_when_idle(app: AppHandle) {
    thread::spawn(move || {
        let mut last_visible = Instant::now();
        while last_visible.elapsed() < IDLE_EXIT_AFTER {
            thread::sleep(CHECK_IDLE_EVERY);
            if windows::any_visible(&app) {
                last_visible = Instant::now();
            }
        }
        app.exit(0);
    });
}

fn main() {
    let built = tauri::Builder::default()
        // One interface only: a second launch shows the window it asks for in the one already
        // running and exits, instead of fighting it for the engine's pipe.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            match requested_window(args) {
                MAIN => windows::show_main(app),
                // The notice itself reaches the running interface through the pipe.
                NOTICE => {}
                _ => windows::show_panel(app),
            }
        }))
        .manage(EngineLink::default())
        .manage(AllowedArt::default())
        .manage(AskedPlace::default())
        .invoke_handler(tauri::generate_handler![
            link::send_to_engine,
            link::take_latest_notice,
            link::watch,
            report_problem,
            windows::hide_window,
            windows::open_main,
            windows::place_window,
            windows::take_asked_place,
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { .. } if window.label() == MAIN => placement::keep(window),
            WindowEvent::Destroyed => window.state::<EngineLink>().forget(window.label()),
            _ => {}
        })
        .setup(|app| {
            if let Err(error) = stapes_win::set_app_id(&app.config().identifier) {
                eprintln!("interface: a pin to the taskbar will not open Stapes: {error}");
            }
            windows::open(app.handle(), requested_window(std::env::args()))?;
            link::follow_engine(app.handle().clone());
            exit_when_idle(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(error) => {
            eprintln!("interface: could not start: {error}");
            std::process::exit(1);
        }
    };
    app.run(|app, event| {
        // The player quit from the tray, or an update or Windows is closing everything. No
        // window hears that it is closing.
        if let RunEvent::Exit = event
            && let Some(window) = app.get_webview_window(MAIN)
        {
            placement::keep(&window.as_ref().window());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn requested(args: &[&str]) -> &'static str {
        requested_window(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn the_panel_opens_unless_a_flag_asks_for_another_window() {
        assert_eq!(requested(&["stapes-ui.exe"]), FLYOUT);
        assert_eq!(requested(&["stapes-ui.exe", NOTICE_FLAG]), NOTICE);
        assert_eq!(requested(&["stapes-ui.exe", MAIN_FLAG]), MAIN);
    }
}
