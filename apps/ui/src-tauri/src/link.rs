//! The link to the engine, over its two named pipes (ADR 0006).
//!
//! Each line the engine writes on the events pipe goes to the web views as an
//! `engine` event; commands from the web views go to the commands pipe. This
//! side also remembers what each window watches, so a window that closes
//! without saying anything (Alt+F4) never leaves the engine metering for nobody.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use stapes_ipc::{COMMANDS_PIPE, EVENTS_PIPE, PROTOCOL_VERSION, ToEngine, ToUi};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::windows::{self, MAIN, NOTICE};

/// How long to wait before trying the engine's pipe again.
const RECONNECT_AFTER: Duration = Duration::from_millis(500);
/// Without an engine for this long, the interface has nothing to show and exits. An engine
/// that is only restarting (an update) is back well before.
const GIVE_UP_AFTER: Duration = Duration::from_secs(5);

/// Something the engine only sends while a window wants it, because it costs work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Subject {
    /// The live level of the game playing now.
    Meters,
    /// Every game Stapes knows.
    Library,
}

impl Subject {
    const fn command(self, enabled: bool) -> ToEngine {
        match self {
            Self::Meters => ToEngine::WatchMeters { enabled },
            Self::Library => ToEngine::WatchLibrary { enabled },
        }
    }
}

/// Which windows watch what.
#[derive(Debug, Default)]
struct Watchers(BTreeMap<Subject, BTreeSet<String>>);

impl Watchers {
    /// Records what `window` wants. Returns whether that changes what the engine must send.
    fn set(&mut self, window: &str, subject: Subject, enabled: bool) -> bool {
        let windows = self.0.entry(subject).or_default();
        let was_watched = !windows.is_empty();
        if enabled {
            windows.insert(window.to_owned());
        } else {
            windows.remove(window);
        }
        was_watched == windows.is_empty()
    }

    /// Everything at least one window watches.
    fn watched(&self) -> Vec<Subject> {
        self.0
            .iter()
            .filter(|(_, windows)| !windows.is_empty())
            .map(|(subject, _)| *subject)
            .collect()
    }
}

/// The connection to the engine, shared by every window.
#[derive(Default)]
pub(crate) struct EngineLink {
    commands: Mutex<Option<File>>,
    watchers: Mutex<Watchers>,
    /// The latest launch notice, kept for a notice window whose page was still loading when
    /// it arrived (an event emitted before the page listens is lost).
    latest_notice: Mutex<Option<String>>,
}

impl EngineLink {
    /// Writes one JSON command line to the engine, connecting first if needed.
    fn send_line(&self, line: &str) -> Result<(), String> {
        let mut pipe = self.commands.lock().map_err(|e| e.to_string())?;
        for _ in 0..2 {
            if pipe.is_none() {
                *pipe = OpenOptions::new().write(true).open(COMMANDS_PIPE).ok();
            }
            let Some(file) = pipe.as_mut() else {
                return Err("the Stapes engine is not running".to_owned());
            };
            if file.write_all(line.as_bytes()).is_ok() {
                return Ok(());
            }
            // The engine restarted: reconnect once and retry.
            *pipe = None;
        }
        Err("lost the connection to the Stapes engine".to_owned())
    }

    /// Sends a command of this side's own. One that does not arrive is not lost: `greet`
    /// says everything again on the next connection.
    fn send(&self, command: &ToEngine) {
        if let Ok(line) = stapes_ipc::encode(command) {
            let _ = self.send_line(&line);
        }
    }

    /// Asks a newly connected engine for what the windows need: the full state, and
    /// everything they watch.
    fn greet(&self) {
        self.send(&ToEngine::Hello {
            protocol: PROTOCOL_VERSION,
        });
        let watched = self.watchers.lock().map(|w| w.watched());
        for subject in watched.unwrap_or_default() {
            self.send(&subject.command(true));
        }
    }

    fn set_watching(&self, window: &str, subject: Subject, enabled: bool) {
        let changed = self
            .watchers
            .lock()
            .is_ok_and(|mut watchers| watchers.set(window, subject, enabled));
        if changed {
            self.send(&subject.command(enabled));
        }
    }

    /// A window closed: it watches nothing any more.
    pub(crate) fn forget(&self, window: &str) {
        for subject in [Subject::Meters, Subject::Library] {
            self.set_watching(window, subject, false);
        }
    }
}

/// Sends one JSON command to the engine.
#[tauri::command]
pub(crate) fn send_to_engine(link: State<'_, EngineLink>, message: String) -> Result<(), String> {
    link.send_line(&format!("{message}\n"))
}

/// Starts or stops what the engine sends only while someone is looking.
#[tauri::command]
pub(crate) fn watch(
    window: WebviewWindow,
    link: State<'_, EngineLink>,
    subject: Subject,
    enabled: bool,
) {
    link.set_watching(window.label(), subject, enabled);
}

/// The latest launch notice, for the notice window to show once its page is ready.
#[tauri::command]
pub(crate) fn take_latest_notice(link: State<'_, EngineLink>) -> Option<String> {
    link.latest_notice.lock().ok()?.take()
}

/// Forwards every line the engine writes to the web views, following it if it restarts and
/// exiting if it is gone.
pub(crate) fn follow_engine(app: AppHandle) {
    thread::spawn(move || {
        let mut last_seen = Instant::now();
        while last_seen.elapsed() < GIVE_UP_AFTER {
            if let Ok(pipe) = File::open(EVENTS_PIPE) {
                app.state::<EngineLink>().greet();
                for line in BufReader::new(pipe).lines() {
                    let Ok(line) = line else { break };
                    route(&app, line);
                }
                last_seen = Instant::now();
            }
            // Wait after a lost connection too, not only after a failed one: reconnecting
            // instantly in a loop would spin the CPU if the engine keeps closing the pipe.
            thread::sleep(RECONNECT_AFTER);
        }
        app.exit(0);
    });
}

/// Delivers one line from the engine, creating the window it is for if needed.
fn route(app: &AppHandle, line: String) {
    let message = stapes_ipc::decode::<ToUi>(&line);
    if let Ok(message) = &message {
        windows::allow_art(app, message);
    }
    // An event only fails to go out while the app is closing.
    let _ = match message {
        Ok(ToUi::ShowPanel) => {
            windows::show_panel(app);
            Ok(())
        }
        Ok(ToUi::ShowMain) => {
            windows::show_main(app);
            Ok(())
        }
        Ok(ToUi::Library(_)) => app.emit_to(MAIN, "engine", line),
        Ok(ToUi::GameOpened(_)) => {
            if let Ok(mut latest) = app.state::<EngineLink>().latest_notice.lock() {
                *latest = Some(line.clone());
            }
            if app.get_webview_window(NOTICE).is_none() {
                // The new window's page picks the notice up with `take_latest_notice`.
                windows::open_later(app, NOTICE);
                return;
            }
            app.emit_to(NOTICE, "engine", line)
        }
        _ => app.emit("engine", line),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_hears_only_about_the_first_and_the_last_window() {
        let mut watchers = Watchers::default();
        assert!(watchers.set("flyout", Subject::Meters, true));
        assert!(!watchers.set("main", Subject::Meters, true));
        assert!(!watchers.set("flyout", Subject::Meters, false));
        assert_eq!(watchers.watched(), [Subject::Meters]);
        assert!(watchers.set("main", Subject::Meters, false));
        assert!(watchers.watched().is_empty());
    }

    #[test]
    fn stopping_twice_changes_nothing() {
        let mut watchers = Watchers::default();
        assert!(!watchers.set("main", Subject::Library, false));
        assert!(watchers.set("main", Subject::Library, true));
        assert!(watchers.set("main", Subject::Library, false));
        assert!(!watchers.set("main", Subject::Library, false));
    }
}
