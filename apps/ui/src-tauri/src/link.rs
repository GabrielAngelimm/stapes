//! The link to the engine, over its two named pipes (ADR 0006).
//!
//! What the engine says goes on to the windows it is for, as `engine` events, and what they ask
//! goes to the commands pipe. This side also remembers what each window watches, so a window
//! that closes without saying anything (Alt+F4) never leaves the engine metering for nobody.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::iter;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use stapes_ipc::{PROTOCOL_VERSION, SessionView, ToEngine, ToUi, commands_pipe, events_pipe};
use stapes_win::pipe::{self, Direction};
use stapes_win::session_id;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::art::allow_art;
use crate::windows::{self, NOTICE};

/// The program this one talks to, installed next to it.
const ENGINE: &str = "stapes-engine.exe";
/// The event the windows listen to.
const EVENT: &str = "engine";
/// How long to wait before trying the engine's pipe again.
const RECONNECT_AFTER: Duration = Duration::from_millis(500);
/// Without an engine for this long, the interface has nothing to show and exits.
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
    const ALL: [Self; 2] = [Self::Meters, Self::Library];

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
    /// Takes note of what `window` wants. Returns whether the engine has to know.
    ///
    /// It does each time a window starts, even with another one watching: what it answers is
    /// the only way a page that just loaded gets the current state.
    fn set(&mut self, window: &str, subject: Subject, enabled: bool) -> bool {
        let windows = self.0.entry(subject).or_default();
        if enabled {
            windows.insert(window.to_owned());
            return true;
        }
        windows.remove(window) && windows.is_empty()
    }

    /// The windows that watch something.
    fn of(&self, subject: Subject) -> Vec<String> {
        let windows = self.0.get(&subject);
        windows.into_iter().flatten().cloned().collect()
    }
}

/// The connection to the engine, shared by every window.
#[derive(Default)]
pub(crate) struct EngineLink {
    commands: Mutex<Option<File>>,
    watchers: Mutex<Watchers>,
    /// The latest launch notice, for a notice window whose page was still loading when it
    /// arrived: an event sent before the page listens is lost.
    latest_notice: Mutex<Option<SessionView>>,
}

impl EngineLink {
    /// Writes one command to the engine, connecting first if needed.
    fn send(&self, command: &ToEngine) -> io::Result<()> {
        let line = stapes_ipc::encode(command)?;
        let mut pipe = lock(&self.commands);
        if let Some(mut open) = pipe.take()
            && open.write_all(line.as_bytes()).is_ok()
        {
            *pipe = Some(open);
            return Ok(());
        }
        // The first command, or the first one after the engine restarted.
        let mut open = connect(&commands_pipe(session_id()), Direction::Inbound)?;
        open.write_all(line.as_bytes())?;
        *pipe = Some(open);
        Ok(())
    }

    /// Asks an engine that just connected for what the windows need: the full state, and
    /// everything they watch.
    fn greet(&self) -> io::Result<()> {
        self.send(&ToEngine::Hello {
            protocol: PROTOCOL_VERSION,
        })?;
        for subject in Subject::ALL {
            if !self.watchers_of(subject).is_empty() {
                self.send(&subject.command(true))?;
            }
        }
        Ok(())
    }

    fn set_watching(&self, window: &str, subject: Subject, enabled: bool) {
        let engine_must_know = lock(&self.watchers).set(window, subject, enabled);
        if engine_must_know {
            // If it does not arrive, `greet` says it on the next connection.
            let _ = self.send(&subject.command(enabled));
        }
    }

    fn watchers_of(&self, subject: Subject) -> Vec<String> {
        lock(&self.watchers).of(subject)
    }

    /// A window closed: it watches nothing any more.
    pub(crate) fn forget(&self, window: &str) {
        for subject in Subject::ALL {
            self.set_watching(window, subject, false);
        }
    }
}

/// Opens one of the engine's pipes.
fn connect(pipe: &str, direction: Direction) -> io::Result<File> {
    let engine = env::current_exe()?.with_file_name(ENGINE);
    pipe::connect(pipe, direction, &engine)
}

/// What these locks guard is never left half changed, so it is still good after a panic.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Sends one command to the engine.
#[tauri::command]
pub(crate) fn send_to_engine(link: State<'_, EngineLink>, command: ToEngine) -> Result<(), String> {
    link.send(&command).map_err(|error| error.to_string())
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

/// The notice that arrived while the page of this window was loading: it is what created it.
#[tauri::command]
pub(crate) fn take_latest_notice(link: State<'_, EngineLink>) -> Option<SessionView> {
    lock(&link.latest_notice).take()
}

/// Delivers everything the engine says, following it if it restarts and exiting if it is gone.
pub(crate) fn follow_engine(app: AppHandle) {
    let pipe = events_pipe(session_id());
    thread::spawn(move || {
        let mut last_seen = Instant::now();
        while last_seen.elapsed() < GIVE_UP_AFTER {
            match connect(&pipe, Direction::Outbound) {
                Ok(pipe) => {
                    if let Err(error) = hear(&app, pipe) {
                        eprintln!("interface: lost the engine: {error}");
                    }
                    last_seen = Instant::now();
                }
                // It is not running.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => eprintln!("interface: cannot reach the engine: {error}"),
            }
            // After a connection that was lost too, and not only after one that failed: with an
            // engine that keeps closing the pipe, this would never stop to breathe.
            thread::sleep(RECONNECT_AFTER);
        }
        app.exit(0);
    });
}

/// Delivers everything the engine says on this connection, until it closes it.
fn hear(app: &AppHandle, pipe: File) -> io::Result<()> {
    let mut lines = BufReader::new(pipe).lines();
    // The engine says hello once it can answer. If it cannot be asked then, the next connection
    // is another chance.
    let Some(hello) = lines.next() else {
        return Ok(());
    };
    app.state::<EngineLink>().greet()?;
    for line in iter::once(hello).chain(lines) {
        match stapes_ipc::decode(&line?) {
            Ok(message) => deliver(app, message),
            Err(error) => eprintln!("interface: {error}"),
        }
    }
    Ok(())
}

/// Takes one message to the windows it is for, creating them if needed.
fn deliver(app: &AppHandle, message: ToUi) {
    allow_art(app, &message);
    let link = app.state::<EngineLink>();
    match message {
        ToUi::ShowPanel => windows::show_panel(app),
        ToUi::ShowMain => windows::show_main(app),
        ToUi::Goodbye => app.exit(0),
        ToUi::GameOpened(ref session) => {
            // A page that is still loading picks it up with `take_latest_notice`.
            *lock(&link.latest_notice) = Some(session.clone());
            if app.get_webview_window(NOTICE).is_some() {
                tell(app, NOTICE, &message);
            } else {
                windows::open_later(app, NOTICE);
            }
        }
        ToUi::Meter(_) => {
            for window in link.watchers_of(Subject::Meters) {
                tell(app, &window, &message);
            }
        }
        ToUi::Library(_) => {
            for window in link.watchers_of(Subject::Library) {
                tell(app, &window, &message);
            }
        }
        ToUi::Hello { .. } | ToUi::Snapshot(_) => {
            let _ = app.emit(EVENT, &message);
        }
    }
}

/// Sends a message to the page of one window. It only fails while the interface is closing.
pub(crate) fn tell(app: &AppHandle, window: &str, message: &ToUi) {
    let _ = app.emit_to(window, EVENT, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_hears_every_window_start_and_only_the_last_one_stop() {
        let mut watchers = Watchers::default();
        assert!(watchers.set("flyout", Subject::Meters, true));
        assert!(watchers.set("main", Subject::Meters, true));
        assert!(!watchers.set("flyout", Subject::Meters, false));
        assert_eq!(watchers.of(Subject::Meters), ["main"]);
        assert!(watchers.set("main", Subject::Meters, false));
        assert!(watchers.of(Subject::Meters).is_empty());
    }

    #[test]
    fn a_page_that_loads_again_gets_everything_again() {
        let mut watchers = Watchers::default();
        assert!(watchers.set("main", Subject::Library, true));
        assert!(watchers.set("main", Subject::Library, true));
        assert_eq!(watchers.of(Subject::Library), ["main"]);
    }

    #[test]
    fn stopping_what_was_never_watched_changes_nothing() {
        let mut watchers = Watchers::default();
        assert!(!watchers.set("main", Subject::Library, false));
        assert!(watchers.set("main", Subject::Library, true));
        assert!(watchers.set("main", Subject::Library, false));
        assert!(!watchers.set("main", Subject::Library, false));
    }
}
