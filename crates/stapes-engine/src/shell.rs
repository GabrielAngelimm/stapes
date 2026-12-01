//! The engine's presence in Windows: the tray icon and starting the interface.

use std::path::{Path, PathBuf};
use std::process::Command;

use stapes_win::tray::TrayIcons;

/// Tray icons, embedded in the engine binary and written to disk for the shell.
const ICONS: [(&str, &[u8]); 6] = [
    (
        "idle-dark.ico",
        include_bytes!("../assets/tray/idle-dark.ico"),
    ),
    (
        "protecting-dark.ico",
        include_bytes!("../assets/tray/protecting-dark.ico"),
    ),
    (
        "paused-dark.ico",
        include_bytes!("../assets/tray/paused-dark.ico"),
    ),
    (
        "idle-light.ico",
        include_bytes!("../assets/tray/idle-light.ico"),
    ),
    (
        "protecting-light.ico",
        include_bytes!("../assets/tray/protecting-light.ico"),
    ),
    (
        "paused-light.ico",
        include_bytes!("../assets/tray/paused-light.ico"),
    ),
];

/// Writes the tray icons under `data_dir/icons` and picks the set that matches the taskbar.
///
/// # Errors
///
/// Fails if the icon files cannot be written.
pub(crate) fn tray_icons(data_dir: &Path) -> std::io::Result<TrayIcons> {
    let folder = data_dir.join("icons");
    std::fs::create_dir_all(&folder)?;
    for (name, bytes) in ICONS {
        let path = folder.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(bytes) {
            std::fs::write(&path, bytes)?;
        }
    }
    let theme = if taskbar_is_light() { "light" } else { "dark" };
    Ok(TrayIcons {
        idle: folder.join(format!("idle-{theme}.ico")),
        protecting: folder.join(format!("protecting-{theme}.ico")),
        paused: folder.join(format!("paused-{theme}.ico")),
    })
}

/// Whether the taskbar uses the light theme (`SystemUsesLightTheme`).
fn taskbar_is_light() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|value| value == 1)
}

/// The interface executable, next to the engine's own.
fn interface_path() -> Option<PathBuf> {
    let engine = std::env::current_exe().ok()?;
    let path = engine.parent()?.join("stapes-ui.exe");
    path.exists().then_some(path)
}

/// Starts the interface process. It shows the panel as soon as it connects.
pub(crate) fn launch_interface() {
    start_interface(&[]);
}

/// Starts the interface on its main window.
pub(crate) fn launch_interface_for_main() {
    start_interface(&["--main"]);
}

/// Starts the interface without opening the panel, to show a launch notice.
pub(crate) fn launch_interface_for_notice() {
    start_interface(&["--notice"]);
}

fn start_interface(args: &[&str]) {
    let Some(path) = interface_path() else {
        tracing::warn!("stapes-ui.exe was not found next to the engine; cannot show the panel");
        return;
    };
    match Command::new(&path).args(args).spawn() {
        Ok(child) => tracing::info!(pid = child.id(), "interface started"),
        Err(error) => tracing::error!(%error, "could not start the interface"),
    }
}
