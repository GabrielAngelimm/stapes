//! The interface's three windows: creating, placing and showing them.
//!
//! Each window is created the first time it is needed, since every web view
//! costs startup time and memory: opening the panel does not pay for the notice.

use std::collections::HashSet;
use std::path::{Component, Path, Prefix};
use std::sync::{Mutex, PoisonError};
use std::thread;

use serde::{Deserialize, Serialize};
use stapes_ipc::{GameArt, GameKey, ToUi};
use stapes_win::window::{hide, show_inactive, text_scale};
use tauri::utils::config::WindowConfig;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, State,
    WebviewWindow, WebviewWindowBuilder,
};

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
/// The only kinds of file a game's images may be.
const ART_EXTENSIONS: [&str; 3] = ["jpg", "jpeg", "png"];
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

/// A window's entry in `tauri.conf.json` at the scale its page is drawn, and that scale: the one of
/// the text of Windows or, on a screen without room for that, the largest at which the whole page
/// still fits.
fn sized(config: &WindowConfig, text: f64, room: LogicalSize<f64>) -> (WindowConfig, f64) {
    let largest = |room: f64, smallest: Option<f64>| smallest.map_or(text, |size| room / size);
    let scale = text
        .min(largest(room.width, config.min_width))
        .min(largest(room.height, config.min_height));
    let sized = WindowConfig {
        width: (config.width * scale).min(room.width),
        height: (config.height * scale).min(room.height),
        min_width: config.min_width.map(|width| width * scale),
        min_height: config.min_height.map(|height| height * scale),
        ..config.clone()
    };
    (sized, scale)
}

/// The most a window may take of a screen (a small laptop, a remote session), so that its title
/// bar and edges stay within reach.
fn room_on(monitor: &Monitor) -> LogicalSize<f64> {
    const SHARE: f64 = 0.96;
    let area = monitor.work_area().size;
    let LogicalSize { width, height } = area.to_logical::<f64>(monitor.scale_factor());
    LogicalSize::new(width * SHARE, height * SHARE)
}

/// Whether the whole window has room on the screen it is on.
fn fits_the_screen(window: &WebviewWindow) -> bool {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return true;
    };
    let area = monitor.work_area().size;
    size.width <= area.width && size.height <= area.height
}

/// Shrinks a window that does not fit the screen it opened on: the player left it on a larger one.
fn fit_to_screen(window: &WebviewWindow, config: &WindowConfig) {
    let (Ok(Some(monitor)), Ok(size)) = (window.current_monitor(), window.outer_size()) else {
        return;
    };
    let room = room_on(&monitor).to_physical::<u32>(monitor.scale_factor());
    let fitted = |size: PhysicalSize<u32>| {
        PhysicalSize::new(size.width.min(room.width), size.height.min(room.height))
    };
    if fitted(size) == size {
        return;
    }
    let smallest = LogicalSize::new(
        config.min_width.unwrap_or_default(),
        config.min_height.unwrap_or_default(),
    );
    let _ = window.set_min_size(Some(fitted(smallest.to_physical(monitor.scale_factor()))));
    let _ = window.set_size(fitted(size));
    let _ = window.center();
}

/// The images the windows may load already: a message comes at every step of a volume change,
/// and allowing a file reads the disk.
#[derive(Debug, Default)]
pub(crate) struct AllowedArt(Mutex<HashSet<String>>);

impl AllowedArt {
    /// The images of a message that were in none before it.
    fn take_new<'a>(&self, message: &'a ToUi) -> Vec<&'a str> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let images = art_in(message).into_iter().flat_map(GameArt::paths);
        images
            .filter(|image| !known.contains(*image) && known.insert((*image).to_owned()))
            .collect()
    }
}

/// Lets the windows load the images a message brings from Steam's cache: only the files the
/// engine listed, never their folders.
pub(crate) fn allow_art(app: &AppHandle, message: &ToUi) {
    let new = app.state::<AllowedArt>().take_new(message);
    for image in new.into_iter().map(Path::new).filter(|path| is_art(path)) {
        let _ = app.asset_protocol_scope().allow_file(image);
    }
}

/// The images of every game in a message.
fn art_in(message: &ToUi) -> Vec<&GameArt> {
    match message {
        ToUi::Snapshot(snapshot) => {
            let open = snapshot.sessions.iter().map(|session| &session.art);
            open.chain(snapshot.recent.iter().map(|game| &game.art))
                .collect()
        }
        ToUi::GameOpened(session) => vec![&session.art],
        ToUi::Library(library) => library.games.iter().map(|game| &game.art).collect(),
        _ => Vec::new(),
    }
}

/// Whether a path is an image in a drive of this computer.
fn is_art(path: &Path) -> bool {
    let is_in_a_drive = path.is_absolute()
        && matches!(
            path.components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
        );
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    is_in_a_drive
        && ART_EXTENSIONS
            .iter()
            .any(|allowed| extension.eq_ignore_ascii_case(allowed))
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
    use stapes_ipc::{SessionState, SessionView};

    use super::*;

    #[test]
    fn each_image_is_allowed_only_once() {
        let allowed = AllowedArt::default();
        let opened = |banner: &str| {
            ToUi::GameOpened(SessionView {
                id: 1,
                game: GameKey("steam:730".to_owned()),
                title: "Jogo".to_owned(),
                state: SessionState::Protecting,
                gain_db: 0.0,
                adjustment_db: 0.0,
                loudness_lufs: None,
                art: GameArt {
                    cover: Some(r"C:\art\cover.jpg".to_owned()),
                    banner: Some(banner.to_owned()),
                    hero: None,
                },
            })
        };
        let first = opened(r"C:\art\banner.jpg");
        assert_eq!(
            allowed.take_new(&first),
            [r"C:\art\cover.jpg", r"C:\art\banner.jpg"]
        );
        assert!(allowed.take_new(&first).is_empty());
        assert_eq!(
            allowed.take_new(&opened(r"C:\art\new.jpg")),
            [r"C:\art\new.jpg"]
        );
    }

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

    #[test]
    fn a_window_grows_with_the_text_of_windows_while_its_page_fits_the_screen() {
        let config = WindowConfig {
            width: 1000.0,
            height: 700.0,
            min_width: Some(800.0),
            min_height: Some(600.0),
            ..WindowConfig::default()
        };
        let size = |text, room: (f64, f64)| {
            let (sized, scale) = sized(&config, text, LogicalSize::from(room));
            let smallest = (sized.min_width, sized.min_height);
            (scale, (sized.width, sized.height), smallest)
        };
        let desktop = (1800.0, 975.0);
        assert_eq!(
            size(1.0, desktop),
            (1.0, (1000.0, 700.0), (Some(800.0), Some(600.0)))
        );
        assert_eq!(
            size(1.5, desktop),
            (1.5, (1500.0, 975.0), (Some(1200.0), Some(900.0)))
        );
        assert_eq!(
            size(2.0, desktop),
            (1.625, (1625.0, 975.0), (Some(1300.0), Some(975.0)))
        );
        assert_eq!(
            size(1.0, (600.0, 500.0)),
            (0.75, (600.0, 500.0), (Some(600.0), Some(450.0)))
        );
    }

    #[test]
    fn only_images_in_a_drive_of_this_computer_are_art() {
        assert!(is_art(Path::new(r"C:\Steam\appcache\librarycache\730.JPG")));
        assert!(!is_art(Path::new(r"librarycache\730.jpg")));
        assert!(!is_art(Path::new(r"C:730.jpg")));
        assert!(!is_art(Path::new(r"\\server\share\730.jpg")));
        assert!(!is_art(Path::new(r"C:\Windows\System32\config\SAM")));
    }
}
