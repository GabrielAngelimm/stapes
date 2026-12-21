//! The main window opens the way the player left it: the same place and size, and maximized if it
//! was.
//!
//! What is kept is a small file next to the web view's own data. Without it, or with one that
//! makes no sense, the window opens as in `tauri.conf.json`.

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use stapes_win::placement::{self, Placement};
use tauri::{Manager, Runtime, WebviewWindow, Window};

/// How the player left the window.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Left {
    placement: Placement,
    maximized: bool,
}

/// Keeps how the window is, for the next time. It is closing.
pub(crate) fn keep(window: &Window) {
    if let Err(error) = write(window) {
        eprintln!("interface: the window will not open where it was: {error}");
    }
}

fn write(window: &Window) -> Result<(), Box<dyn Error>> {
    let left = Left {
        placement: placement::of(window.hwnd()?.0)?,
        maximized: window.is_maximized()?,
    };
    Ok(fs::write(file(window)?, serde_json::to_vec(&left)?)?)
}

/// Puts the window, still hidden, the way it was. Returns whether there was something to go by.
pub(crate) fn restore(window: &WebviewWindow) -> bool {
    read(window).is_ok()
}

fn read(window: &WebviewWindow) -> Result<(), Box<dyn Error>> {
    let left: Left = serde_json::from_slice(&fs::read(file(window)?)?)?;
    placement::restore(window.hwnd()?.0, left.placement)?;
    if left.maximized {
        // Hidden as it is, the window only takes note, and is already maximized when it shows up.
        window.maximize()?;
    }
    Ok(())
}

fn file<R: Runtime>(window: &impl Manager<R>) -> tauri::Result<PathBuf> {
    Ok(window.path().app_local_data_dir()?.join("window.json"))
}
