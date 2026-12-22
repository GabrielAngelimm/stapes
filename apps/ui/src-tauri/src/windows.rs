//! The interface's three windows: creating, placing and showing them.
//!
//! Each window is created the first time it is needed, since every web view
//! costs startup time and memory: opening the panel does not pay for the notice.

use std::sync::{Mutex, PoisonError};
use std::thread;

use serde::{Deserialize, Serialize};
use stapes_ipc::{GameKey, ToUi};
use stapes_win::window::{hide, show_inactive, text_scale};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::size::{fit_to_screen, fits_the_screen, room_on, sized};
use crate::{link, placement};

/// The tray panel, as labeled in `tauri.conf.json`.
pub(crate) const FLYOUT: &str = "flyout";
/// The launch notice, as labeled in `tauri.conf.json`.
pub(crate) const NOTICE: &str = "notice";
/// The main window, as labeled in `tauri.conf.json`.
pub(crate) const MAIN: &str = "main";

/// Gap between a window and the screen edges, in logical pixels.
const EDGE_GAP: f64 = 12.0;
/// Width of the panel and the notice, as in the design system.
const WINDOW_WIDTH: f64 = 360.0;
/// What every web view starts with, to stay light (`docs/desempenho.md`): it draws on the
/// processor, not on the graphics card, and nothing updates or syncs on its own. The disabled
/// features are the ones Tauri turns off when nobody passes arguments.
const BROWSER_ARGS: &str = "--disable-gpu --disable-background-networking --disable-component-update --disable-sync \
     --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
/// Tells the main window's page that it was asked to go somewhere.
const PLACE_ASKED: &str = "place-asked";

/// Held while a window is being created, so two requests for the same window (a double
/// click on the tray icon, two games opening at once) cannot build it twice.
static OPENING: Mutex<()> = Mutex::new(());

/// Somewhere in the main window that another window takes the player to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(crate) enum Place {
    /// A game, open in the library.
    Game { game: GameKey },
    /// Where the player picks their volume.
    Volume,
}

/// Where the main window was asked to go. It waits here for the page, which may still be
/// loading: an event sent before it listens is lost.
#[derive(Debug, Default)]
pub(crate) struct AskedPlace(Mutex<Option<Place>>);

impl AskedPlace {
    fn replace(&self, place: Option<Place>) -> Option<Place> {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut asked, place)
    }
}

/// Opens the main window, or brings it to the front, and takes it to `place`.
#[tauri::command]
pub(crate) fn open_main(app: AppHandle, asked: State<'_, AskedPlace>, place: Option<Place>) {
    if place.is_some() {
        asked.replace(place);
        let _ = app.emit_to(MAIN, PLACE_ASKED, ());
    }
    show_main(&app);
}

/// Where the main window was asked to go, if it has not been told yet.
#[tauri::command]
pub(crate) fn take_asked_place(asked: State<'_, AskedPlace>) -> Option<Place> {
    asked.replace(None)
}

/// Sizes a window to its content, as far as the screen goes, and shows it above the
/// notification area. The page counts `height` in pixels of its own, and a web view draws them
/// larger along with the text of Windows.
#[tauri::command]
pub(crate) fn place_window(window: WebviewWindow, height: f64) -> Result<(), String> {
    fit_above_the_clock(&window, height)
        .and_then(|()| appear(&window))
        .map_err(|e| e.to_string())
}

/// Hides the panel or the notice.
#[tauri::command]
pub(crate) fn hide_window(window: WebviewWindow) -> Result<(), String> {
    disappear(&window).map_err(|e| e.to_string())
}

/// The panel is also focused, because it hides when it loses focus. The notice never is, so a
/// game that is starting keeps it. Tauri has no way to ask for that, and never knows that the
/// notice is on screen.
fn appear(window: &WebviewWindow) -> tauri::Result<()> {
    if window.is_visible()? {
        // Its content changed. The focus is where the player left it.
        return Ok(());
    }
    if window.label() == NOTICE {
        show_inactive(window.hwnd()?.0);
        return Ok(());
    }
    window.show()?;
    window.set_focus()
}

fn disappear(window: &WebviewWindow) -> tauri::Result<()> {
    if window.label() == NOTICE {
        hide(window.hwnd()?.0);
        return Ok(());
    }
    window.hide()
}

fn fit_above_the_clock(window: &WebviewWindow, height: f64) -> tauri::Result<()> {
    // The notification area is on the main screen, which the player may have changed since the
    // window was created.
    if let Some(monitor) = window.primary_monitor()? {
        let area = monitor.work_area();
        let scale = monitor.scale_factor();
        let is_there = window
            .current_monitor()?
            .is_some_and(|current| current.position() == monitor.position());
        if !is_there {
            // First of all: the size depends on the scale of the screen the window is on.
            window.set_position(*monitor.position())?;
        }
        let room = f64::from(area.size.height) / scale - 2.0 * EDGE_GAP;
        let text = text_scale();
        window.set_size(LogicalSize::new(
            WINDOW_WIDTH * text,
            (height * text).min(room),
        ))?;
        let size = window.outer_size()?;
        let gap = physical(EDGE_GAP * scale);
        window.set_position(PhysicalPosition::new(
            area.position.x + signed(area.size.width) - signed(size.width) - gap,
            area.position.y + signed(area.size.height) - signed(size.height) - gap,
        ))?;
    }
    Ok(())
}

/// Shows the panel: tells its page to, or creates its window, which shows itself when ready.
pub(crate) fn show_panel(app: &AppHandle) {
    if app.get_webview_window(FLYOUT).is_some() {
        link::tell(app, FLYOUT, &ToUi::ShowPanel);
    } else {
        open_later(app, FLYOUT);
    }
}

/// Shows the main window: brings it to the front, or creates it (its page shows it when ready).
pub(crate) fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    } else {
        open_later(app, MAIN);
    }
}

/// Whether the player can see any window.
pub(crate) fn any_visible(app: &AppHandle) -> bool {
    app.webview_windows()
        .values()
        .any(|window| window.is_visible().unwrap_or(false))
}

/// Creates a window from its entry in `tauri.conf.json`, unless it exists already.
pub(crate) fn open(app: &AppHandle, label: &str) -> Result<(), String> {
    let _opening = OPENING.lock().map_err(|e| e.to_string())?;
    if app.get_webview_window(label).is_some() {
        return Ok(());
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .ok_or_else(|| format!("the {label} window is missing from tauri.conf.json"))?;
    let text = text_scale();
    let (config, scale) = match app.primary_monitor() {
        Ok(Some(monitor)) => sized(config, text, room_on(&monitor)),
        _ => (config.clone(), text),
    };
    let window = WebviewWindowBuilder::from_config(app, &config)
        .and_then(|window| window.additional_browser_args(BROWSER_ARGS).build())
        .map_err(|e| e.to_string())?;
    if scale < text {
        // The web view already draws the page as large as the text of Windows.
        let _ = window.set_zoom(scale / text);
    }
    // The player left it on a screen that may have changed since.
    if label == MAIN && !(placement::restore(&window) && fits_the_screen(&window)) {
        fit_to_screen(&window, &config);
    }
    Ok(())
}

/// Creates a window off the calling thread: building one on the event loop's own thread
/// (where the single-instance callback runs) would deadlock on Windows.
pub(crate) fn open_later(app: &AppHandle, label: &'static str) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = open(&app, label) {
            eprintln!("interface: could not open the {label} window: {error}");
        }
    });
}

/// Rounds a logical measurement scaled to physical pixels.
#[allow(clippy::cast_possible_truncation)]
fn physical(value: f64) -> i32 {
    // Screen gaps are a few dozen pixels: far inside i32.
    value.round() as i32
}

/// A size as a coordinate offset.
fn signed(pixels: u32) -> i32 {
    i32::try_from(pixels).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_told_once_where_to_go() {
        let asked = AskedPlace::default();
        let game = Place::Game {
            game: GameKey("steam:730".to_owned()),
        };
        asked.replace(Some(Place::Volume));
        asked.replace(Some(game.clone()));
        assert_eq!(asked.replace(None), Some(game));
        assert_eq!(asked.replace(None), None);
    }
}
