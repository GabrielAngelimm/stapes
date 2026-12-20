//! What the engine shows in Windows: the tray icon and, on demand, the interface.

use std::env;
use std::io;
use std::process::Command;

use stapes_win::tray::{ThemedIcon, TrayIcons};

/// The tray icons, by the resource ids `build.rs` gives them.
pub(crate) const TRAY_ICONS: TrayIcons = TrayIcons {
    idle: ThemedIcon {
        on_dark: 2,
        on_light: 3,
    },
    protecting: ThemedIcon {
        on_dark: 4,
        on_light: 5,
    },
};

/// What the interface opens with.
#[derive(Debug, Clone, Copy)]
pub(crate) enum View {
    /// The panel, next to the tray.
    Panel,
    /// The main window.
    Main,
    /// Only the notice that a game opened.
    Notice,
}

/// Starts the interface, which is a program of its own next to the engine.
pub(crate) fn launch_interface(view: View) {
    match start(view) {
        Ok(process) => tracing::info!(process, ?view, "interface started"),
        Err(error) => tracing::error!(%error, "could not start the interface"),
    }
}

fn start(view: View) -> io::Result<u32> {
    let option: &[&str] = match view {
        View::Panel => &[],
        View::Main => &["--main"],
        View::Notice => &["--notice"],
    };
    let interface = env::current_exe()?.with_file_name("stapes-ui.exe");
    let process = Command::new(interface).args(option).spawn()?;
    Ok(process.id())
}
