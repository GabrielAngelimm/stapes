//! The orchestrator: the one thread that owns every session.
//!
//! It receives events, asks the pure core which gain each game gets, and
//! applies it to Windows and the database. Only this thread touches session
//! state, so the domain needs no locks. It also keeps the interface and the
//! tray icon in step with what it manages.
//!
//! - this file: the loop, when it has to wake up on its own, and the way out;
//! - `sessions`: games opening, being measured, changing and closing;
//! - `listening`: what is being measured and metered;
//! - `choices`: what the player changes;
//! - `interface`: what the windows ask for, and what they are shown;
//! - `clock`: the time games glide on.

mod choices;
mod clock;
mod interface;
mod listening;
mod sessions;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use stapes_core::{GameId, SessionId};
use stapes_ipc::ToUi;
use stapes_win::tray::{Tray, TrayEvent, TrayState};

use crate::artwork::Artwork;
use crate::events::EngineEvent;
use crate::ipc::UiOutbox;
use crate::listener::{Captures, Listener};
use crate::outputs::Outputs;
use crate::records::Records;
use crate::shell::{Launcher, View};
use crate::steam::CatalogReader;
use crate::tracked::Tracked;
use clock::Clock;
use interface::{Notice, Watching};
use listening::Listening;

/// How often the gain moves while a game glides to its volume.
const GLIDE_EVERY: Duration = Duration::from_millis(66);
/// How often open games are checked: whether they closed, and whether their volume changed
/// and has to be recorded.
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// Dealing with an event takes far less. Longer, and the games waited, which the log tells.
const HELD_UP_AFTER: Duration = Duration::from_millis(50);

/// What an orchestrator is put together from.
pub(crate) struct Parts {
    pub(crate) records: Records,
    pub(crate) outputs: Outputs,
    pub(crate) catalog_reader: CatalogReader,
    pub(crate) artwork: Artwork,
    pub(crate) interface: Launcher,
    pub(crate) ui: UiOutbox,
    pub(crate) tray: Option<Tray>,
    pub(crate) events: Sender<EngineEvent>,
    /// A test or a debug build leaves the Windows startup entry alone.
    pub(crate) is_development: bool,
}

/// Owns every managed session until the engine stops.
pub(crate) struct Orchestrator {
    records: Records,
    outputs: Outputs,
    catalog_reader: CatalogReader,
    artwork: Artwork,
    interface: Launcher,
    ui: UiOutbox,
    tray: Option<Tray>,
    events: Sender<EngineEvent>,
    is_development: bool,
    /// The clock sessions glide on.
    clock: Clock,
    open: HashMap<SessionId, Tracked>,
    /// What hears the games: the measurements and the live meter.
    captures: Captures,
    measurements: HashMap<GameId, Listening>,
    live_meter: Option<(SessionId, Listener)>,
    last_check: Instant,
    watching: Watching,
    /// Waits for the interface to start.
    notice: Option<Notice>,
    /// What the tray icon shows.
    tray_state: TrayState,
}

impl Orchestrator {
    pub(crate) fn new(parts: Parts) -> Self {
        Self {
            records: parts.records,
            outputs: parts.outputs,
            catalog_reader: parts.catalog_reader,
            artwork: parts.artwork,
            interface: parts.interface,
            ui: parts.ui,
            tray: parts.tray,
            events: parts.events,
            is_development: parts.is_development,
            clock: Clock::start(),
            open: HashMap::new(),
            captures: Captures::default(),
            measurements: HashMap::new(),
            live_meter: None,
            last_check: Instant::now(),
            watching: Watching::default(),
            notice: None,
            tray_state: TrayState::default(),
        }
    }

    /// Processes events until told to stop, and then gives every volume back.
    pub(crate) fn run(mut self, events: &Receiver<EngineEvent>) {
        self.read_library();
        while self.step(events) {}
        self.close(events);
    }

    /// Waits for an event, or until something is due, and deals with it. Returns whether to
    /// go on.
    fn step(&mut self, events: &Receiver<EngineEvent>) -> bool {
        let event = match self.next_work() {
            Some(wait) => events.recv_timeout(wait),
            None => events.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let busy = Instant::now();
        let goes_on = match event {
            Ok(event) => self.on_event(event),
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => false,
        };
        if goes_on {
            self.advance();
        }
        let took = busy.elapsed();
        if took > HELD_UP_AFTER {
            tracing::warn!(
                ms = took.as_millis(),
                "the engine was held up; the games waited"
            );
        }
        goes_on
    }

    /// Deals with one event. Returns `false` for the ones that mean to stop.
    fn on_event(&mut self, event: EngineEvent) -> bool {
        match event {
            EngineEvent::Opened(opened) => self.on_opened(*opened),
            EngineEvent::LeftAlone(left) => self.on_left_alone(&left),
            EngineEvent::LibraryChanged => self.read_library(),
            EngineEvent::CatalogRead(catalog) => self.on_catalog_read(catalog),
            EngineEvent::VolumeChanged { session, change } => {
                self.on_volume_changed(session, change);
            }
            EngineEvent::SliderMoved { session } => self.on_slider_moved(session),
            EngineEvent::Heard { session, audible } => self.on_heard(session, audible),
            EngineEvent::Measured { session, reading } => self.on_measured(session, reading),
            EngineEvent::Meter {
                session,
                input,
                output,
            } => self.on_meter(session, input, output),
            EngineEvent::UiClosed => self.on_ui_closed(),
            EngineEvent::Command(command) => self.on_command(command),
            EngineEvent::DevicesChanged => self.outputs.on_change(),
            EngineEvent::Tray(TrayEvent::Open) => self.show(&ToUi::ShowPanel, View::Panel),
            EngineEvent::Tray(TrayEvent::OpenWindow) => self.show(&ToUi::ShowMain, View::Main),
            EngineEvent::Tray(TrayEvent::Quit) | EngineEvent::Shutdown => return false,
        }
        true
    }

    /// How long until something has to happen without an event. `None` with no game open and
    /// no output to look at again: the engine sleeps until Windows or the interface calls.
    fn next_work(&self) -> Option<Duration> {
        if self.is_gliding() {
            return Some(GLIDE_EVERY);
        }
        let check =
            (!self.open.is_empty()).then(|| CHECK_EVERY.saturating_sub(self.last_check.elapsed()));
        check.into_iter().chain(self.outputs.next_work()).min()
    }

    /// Does whatever is due by now.
    fn advance(&mut self) {
        let mut changed = self.glide();
        self.outputs.advance();
        if self.last_check.elapsed() >= CHECK_EVERY {
            self.last_check = Instant::now();
            self.settle();
            changed |= self.sweep();
        }
        if changed {
            self.publish();
        }
    }

    fn is_gliding(&self) -> bool {
        self.open.values().any(|open| open.session.is_gliding())
    }

    /// Moves the games that are gliding a step closer. Returns whether any is.
    fn glide(&mut self) -> bool {
        let now = self.now();
        self.change_sessions(None, |session| session.tick(now))
    }

    /// Now, on the clock sessions glide on.
    fn now(&mut self) -> Duration {
        self.clock.now()
    }

    /// Gives every open game the player's own volume back. They glide to it, like in any other
    /// change, so nothing jumps up.
    fn close(mut self, events: &Receiver<EngineEvent>) {
        // First, so whoever opens Stapes again sees that this one is on its way out.
        self.tray = None;
        self.ui.send(&ToUi::Goodbye);
        self.live_meter = None;
        self.measurements.clear();
        self.outputs.close();
        loop {
            while let Ok(event) = events.try_recv() {
                match event {
                    // It opened right before the outputs stopped being watched.
                    EngineEvent::Opened(opened) => {
                        self.track(*opened);
                    }
                    EngineEvent::VolumeChanged { session, change } => {
                        self.on_volume_changed(session, change);
                    }
                    _ => {}
                }
            }
            let now = self.now();
            for open in self.open.values_mut().filter(|open| !open.is_leaving()) {
                open.leave(now);
            }
            if !self.is_gliding() {
                break;
            }
            thread::sleep(GLIDE_EVERY);
            self.glide();
        }
        for open in self.open.values() {
            self.let_go(open);
        }
        tracing::info!(
            sessions = self.open.len(),
            "engine stopped; the player's volumes are back"
        );
    }
}
