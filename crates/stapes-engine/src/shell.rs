//! What the engine shows in Windows: the tray icon and, on demand, the interface.

use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use stapes_win::tray::{ThemedIcon, TrayIcons};

use crate::logging;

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
#[derive(Debug)]
pub(crate) struct Launcher {
    data_dir: PathBuf,
}

impl Launcher {
    /// With nowhere to show them, the interface writes its errors to the log in `data_dir`.
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
        }
    }

    /// Starts the interface on one of its windows.
    pub(crate) fn open(&self, view: View) {
        match self.start(view) {
            Ok(process) => tracing::info!(process, ?view, "interface started"),
            Err(error) => tracing::error!(%error, "could not start the interface"),
        }
    }

    fn start(&self, view: View) -> io::Result<u32> {
        let option: &[&str] = match view {
            View::Panel => &[],
            View::Main => &["--main"],
            View::Notice => &["--notice"],
        };
        let errors = logging::shared(&self.data_dir).map_or_else(|_| Stdio::null(), Stdio::from);
        let process = Command::new(env::current_exe()?.with_file_name("stapes-ui.exe"))
            .args(option)
            .stderr(errors)
            .spawn()?;
        Ok(process.id())
    }
}
