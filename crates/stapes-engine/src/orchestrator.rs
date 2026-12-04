//! The orchestrator: the one thread that owns every session.
//!
//! It receives events, asks the pure core which gain each game gets, and
//! applies it to Windows and the database. Only this thread touches session
//! state, so the domain needs no locks. It also keeps the interface and the
//! tray icon in step with what it manages.
//!
//! - this file: the loop, and when it has to wake up on its own;
//! - `sessions`: games opening, being measured, changing and closing;
//! - `listening`: what is being measured and metered;
//! - `interface`: what the windows ask for, and what they are shown.

mod interface;
mod listening;
mod sessions;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use stapes_audio_win::SessionWatcher;
use stapes_core::{GameId, Phase, SessionId};
use stapes_ipc::SessionView;
use stapes_store::Store;
use stapes_win::tray::{Tray, TrayEvent, TrayState};

use crate::artwork::Artwork;
use crate::events::EngineEvent;
use crate::ipc::UiOutbox;
use crate::knowledge::Knowledge;
use crate::measure::LiveMeter;
use crate::tracked::Tracked;
use listening::Listening;

/// How often the gain moves while a game glides to its volume.
const RAMP_EVERY: Duration = Duration::from_millis(66);
/// How often open games are checked: whether they closed, and whether their volume changed
/// and has to be recorded.
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// How long to wait after an output change before rescanning: Windows announces one
/// physical change as several events.
const RESCAN_AFTER: Duration = Duration::from_millis(750);

/// Starts watching the audio outputs as they are now.
pub(crate) type WatchOutputs = Box<dyn Fn() -> Result<SessionWatcher, String>>;

/// The audio outputs being watched, and how to watch them again when they change.
pub(crate) struct Outputs {
    watcher: Option<SessionWatcher>,
    watch: WatchOutputs,
}

impl Outputs {
    /// Starts watching the outputs that exist now.
    ///
    /// # Errors
    ///
    /// Fails if the Windows audio service is unavailable.
    pub(crate) fn watch(watch: WatchOutputs) -> Result<Self, String> {
        Ok(Self {
            watcher: Some(watch()?),
            watch,
        })
    }

    /// Watches the outputs as they are now. Managed sessions carry on untouched; sessions on
    /// a new output (or opened while none existed) are picked up.
    fn rescan(&mut self) {
        self.watcher = None;
        match (self.watch)() {
            Ok(watcher) => self.watcher = Some(watcher),
            Err(error) => tracing::warn!(%error, "could not watch the new audio outputs"),
        }
    }
}

/// What the interface's windows want to keep receiving.
#[derive(Debug, Clone, Copy, Default)]
struct Watching {
    meters: bool,
    library: bool,
}

/// Owns every managed session until the engine shuts down.
pub(crate) struct Orchestrator {
    store: Store,
    knowledge: Arc<Mutex<Knowledge>>,
    events: Sender<EngineEvent>,
    /// When the engine started: the clock sessions run on.
    epoch: Instant,
    outputs: Outputs,
    rescan_at: Option<Instant>,
    tracked: HashMap<SessionId, Tracked>,
    measurements: HashMap<GameId, Listening>,
    last_check: Instant,
    ui: UiOutbox,
    watching: Watching,
    live_meter: Option<(SessionId, LiveMeter)>,
    pending_notice: Option<SessionView>,
    artwork: Artwork,
    tray: Option<Tray>,
    tray_state: Option<TrayState>,
}

impl Orchestrator {
    pub(crate) fn new(
        store: Store,
        knowledge: Arc<Mutex<Knowledge>>,
        events: Sender<EngineEvent>,
        outputs: Outputs,
        ui: UiOutbox,
        tray: Option<Tray>,
    ) -> Self {
        Self {
            store,
            knowledge,
            events,
            epoch: Instant::now(),
            outputs,
            rescan_at: None,
            tracked: HashMap::new(),
            measurements: HashMap::new(),
            last_check: Instant::now(),
            ui,
            watching: Watching::default(),
            live_meter: None,
            pending_notice: None,
            artwork: Artwork::find(),
            tray,
            tray_state: None,
        }
    }

    /// Processes events until [`EngineEvent::Shutdown`], then gives every volume back.
    pub(crate) fn run(mut self, events: &Receiver<EngineEvent>) {
        self.update_tray();
        loop {
            let event = match self.next_work() {
                Some(wait) => events.recv_timeout(wait),
                None => events.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(EngineEvent::Shutdown | EngineEvent::Tray(TrayEvent::Quit))
                | Err(RecvTimeoutError::Disconnected) => break,
                Ok(EngineEvent::Opened(opened)) => self.on_opened(*opened),
                Ok(EngineEvent::OpenedIgnored(identity)) => self.on_opened_ignored(&identity),
                Ok(EngineEvent::VolumeChanged { session, change }) => {
                    self.on_volume_changed(session, change);
                }
                Ok(EngineEvent::Heard { game, audible }) => self.on_heard(&game, audible),
                Ok(EngineEvent::Measured { game, loudness }) => self.on_measured(&game, loudness),
                Ok(EngineEvent::Meter {
                    session,
                    input,
                    output,
                }) => self.on_meter(session, input, output),
                Ok(EngineEvent::UiClosed) => self.on_ui_closed(),
                Ok(EngineEvent::Command(command)) => self.on_command(command),
                Ok(EngineEvent::Tray(TrayEvent::Open)) => self.on_tray_open(),
                Ok(EngineEvent::Tray(TrayEvent::OpenWindow)) => self.on_tray_open_window(),
                Ok(EngineEvent::DevicesChanged) => {
                    self.rescan_at = Some(Instant::now() + RESCAN_AFTER);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.advance();
        }
        self.shutdown();
    }

    /// How long until something has to happen without an event. `None` with no game open and
    /// no rescan due: the engine sleeps until Windows or the interface calls.
    fn next_work(&self) -> Option<Duration> {
        let ramping = |tracked: &Tracked| matches!(tracked.session.phase(), Phase::Ramping { .. });
        if self.tracked.values().any(ramping) {
            return Some(RAMP_EVERY);
        }
        let check = (!self.tracked.is_empty())
            .then(|| CHECK_EVERY.saturating_sub(self.last_check.elapsed()));
        let rescan = self
            .rescan_at
            .map(|at| at.saturating_duration_since(Instant::now()));
        check.into_iter().chain(rescan).min()
    }

    /// Does whatever is due by now.
    fn advance(&mut self) {
        let now = self.now();
        let mut changed = self.change_sessions(None, |session| session.tick(now));
        if self.rescan_at.is_some_and(|at| Instant::now() >= at) {
            self.rescan_at = None;
            self.outputs.rescan();
        }
        if self.last_check.elapsed() >= CHECK_EVERY {
            self.last_check = Instant::now();
            self.settle_volumes();
            changed |= self.sweep_closed();
        }
        if changed {
            self.publish();
        }
    }

    /// Now, on the clock sessions run on.
    fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    /// Gives every open game the player's own volume back.
    fn shutdown(mut self) {
        self.live_meter = None;
        self.measurements.clear();
        let open = std::mem::take(&mut self.tracked);
        let games = open.len();
        for tracked in open.into_values() {
            self.let_go(&tracked);
        }
        tracing::info!(games, "engine stopped; the player's volumes are back");
    }
}
