//! What the engine shows in Windows: the tray icon and, on demand, the interface.

use std::env;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// The panel, next to the tray.
    Panel,
    /// The main window.
    Main,
    /// Only the notice that a game opened.
    Notice,
}

/// Starts the interface on one of its windows. Returns its process.
type Start = dyn Fn(View) -> io::Result<u32> + Send + Sync;

/// Starts the interface, which is a program of its own next to the engine.
pub(crate) struct Launcher {
    start: Arc<Start>,
}

impl Launcher {
    /// With nowhere to show them, the interface writes its errors to the log in `data_dir`.
    pub(crate) fn new(data_dir: &Path) -> Self {
        let data_dir = data_dir.to_owned();
        Self::with(move |view| start(&data_dir, view))
    }

    pub(crate) fn with(start: impl Fn(View) -> io::Result<u32> + Send + Sync + 'static) -> Self {
        Self {
            start: Arc::new(start),
        }
    }

    /// Starts the interface on one of its windows, on a thread of its own: Windows can take a
    /// fifth of a second to create a process, and the game that just opened may need its volume
    /// put back before that. Whoever is about to exit waits for the thread, or it goes along.
    pub(crate) fn open(&self, view: View) -> JoinHandle<()> {
        let start = Arc::clone(&self.start);
        thread::spawn(move || match start(view) {
            Ok(process) => tracing::info!(process, ?view, "interface started"),
            Err(error) => tracing::error!(%error, "could not start the interface"),
        })
    }
}

fn start(data_dir: &Path, view: View) -> io::Result<u32> {
    let option: &[&str] = match view {
        View::Panel => &[],
        View::Main => &["--main"],
        View::Notice => &["--notice"],
    };
    let errors = logging::shared(data_dir).map_or_else(|_| Stdio::null(), Stdio::from);
    let process = Command::new(env::current_exe()?.with_file_name("stapes-ui.exe"))
        .args(option)
        .stderr(errors)
        .spawn()?;
    Ok(process.id())
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, mpsc};
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn whoever_opens_the_interface_does_not_wait_for_it() {
        const PATIENCE: Duration = Duration::from_secs(10);
        let (go, wait) = mpsc::channel();
        let (started, opened) = mpsc::channel();
        let wait = Mutex::new(wait);
        let launcher = Launcher::with(move |view| {
            let _ = wait.lock().unwrap().recv_timeout(PATIENCE);
            let _ = started.send(view);
            Ok(1)
        });
        let asked = Instant::now();
        launcher.open(View::Notice);
        assert!(asked.elapsed() < PATIENCE / 2);
        go.send(()).unwrap();
        assert_eq!(opened.recv_timeout(PATIENCE), Ok(View::Notice));
    }
}
