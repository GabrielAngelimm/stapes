//! The orchestrator: the one thread that owns every session.
//!
//! It receives events, asks the pure core what to do, and executes the
//! resulting effects against Windows and the database. Only this thread
//! touches session state, so the domain needs no locks. It also keeps the
//! interface and the tray icon in step with what it manages.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioSession, SessionWatcher};
use stapes_core::{
    Adjustment, Decibels, Effect, GainPolicy, GameId, Lufs, Reference, Session, SessionId,
};
use stapes_ipc::{MeterFrame, PROTOCOL_VERSION, RecentGame, SessionView, Snapshot, ToEngine, ToUi};
use stapes_store::Store;
use stapes_win::tray::{Tray, TrayEvent, TrayState};

use crate::ceiling::Ceiling;
use crate::events::{EngineEvent, Opened};
use crate::ipc::UiOutbox;
use crate::knowledge::{GameIdentity, Knowledge};
use crate::measure::{LiveMeter, Measurement};
use crate::steam::Covers;
use crate::{library, settings, shell, view};

/// How often timed phases (the gain ramp) advance.
const TICK: Duration = Duration::from_millis(66);
/// How often closed sessions are swept.
const SWEEP_EVERY: Duration = Duration::from_secs(1);
/// How long to wait after an output change before rescanning: Windows announces one
/// physical change as several events.
const RESCAN_AFTER: Duration = Duration::from_millis(750);
/// How many recent games the panel lists.
const RECENT_GAMES: usize = 3;

/// Builds a fresh session watcher over the current outputs.
pub(crate) type WatchSessions = Box<dyn Fn() -> Result<SessionWatcher, String>>;

/// One session the engine manages.
struct Tracked {
    audio: AudioSession,
    session: Session,
    identity: GameIdentity,
    executable: String,
    /// The player's own mixer volume; Stapes' gain applies under it.
    ceiling: Ceiling,
    measurement: Option<Measurement>,
}

/// Owns every managed session until the engine shuts down.
pub(crate) struct Orchestrator {
    store: Store,
    knowledge: Arc<Mutex<Knowledge>>,
    events: Sender<EngineEvent>,
    epoch: Instant,
    tracked: HashMap<SessionId, Tracked>,
    last_sweep: Instant,
    ui: UiOutbox,
    tray: Option<Tray>,
    tray_state: Option<TrayState>,
    watching_meters: bool,
    watching_library: bool,
    /// Found the first time the main window asks for the library.
    covers: Option<Covers>,
    live_meter: Option<(SessionId, LiveMeter)>,
    sessions: Option<SessionWatcher>,
    watch_sessions: Option<WatchSessions>,
    rescan_at: Option<Instant>,
    pending_notice: Option<SessionView>,
}

impl Orchestrator {
    pub(crate) fn new(
        store: Store,
        knowledge: Arc<Mutex<Knowledge>>,
        events: Sender<EngineEvent>,
        epoch: Instant,
        ui: UiOutbox,
        tray: Option<Tray>,
    ) -> Self {
        Self {
            store,
            knowledge,
            events,
            epoch,
            tracked: HashMap::new(),
            last_sweep: Instant::now(),
            ui,
            tray,
            tray_state: None,
            watching_meters: false,
            watching_library: false,
            covers: None,
            live_meter: None,
            sessions: None,
            watch_sessions: None,
            rescan_at: None,
            pending_notice: None,
        }
    }

    /// Hands over the session watcher and how to rebuild it when outputs change.
    pub(crate) fn with_session_watcher(
        mut self,
        sessions: SessionWatcher,
        rebuild: WatchSessions,
    ) -> Self {
        self.sessions = Some(sessions);
        self.watch_sessions = Some(rebuild);
        self
    }

    /// Processes events until [`EngineEvent::Shutdown`], then restores every volume.
    pub(crate) fn run(mut self, events: &Receiver<EngineEvent>) {
        self.update_tray();
        loop {
            match events.recv_timeout(TICK) {
                Ok(EngineEvent::Shutdown | EngineEvent::Tray(TrayEvent::Quit))
                | Err(RecvTimeoutError::Disconnected) => break,
                Ok(EngineEvent::Opened(opened)) => self.on_opened(*opened),
                Ok(EngineEvent::Measured { session, result }) => self.on_measured(session, result),
                Ok(EngineEvent::Meter {
                    session,
                    input,
                    output,
                }) => self.on_meter(session, input, output),
                // The state goes out when a window says hello (`on_ui_hello`), not on connect.
                Ok(EngineEvent::UiConnected) => self.on_ui_connected(),
                Ok(EngineEvent::Command(command)) => self.on_command(command),
                Ok(EngineEvent::Tray(TrayEvent::Open)) => self.on_tray_open(),
                Ok(EngineEvent::Tray(TrayEvent::OpenWindow)) => self.on_tray_open_window(),
                Ok(EngineEvent::DevicesChanged) => {
                    self.rescan_at = Some(Instant::now() + RESCAN_AFTER);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        self.shutdown();
    }

    fn now(&self) -> Duration {
        self.epoch.elapsed()
    }

    // ----- Sessions ---------------------------------------------------------------------------

    fn on_opened(&mut self, opened: Opened) {
        let Opened {
            audio,
            session,
            identity,
            executable,
            original,
            ceiling,
            pending,
            latency,
            fresh,
        } = opened;
        if let Some(original) = original
            && let Err(error) = self.store.remember_original(&executable, original)
        {
            tracing::error!(%error, game = %identity.title, "could not record the original volume");
        }
        tracing::info!(
            game = %identity.title,
            gain = %session.gain(),
            latency_ms = latency.as_secs_f64() * 1000.0,
            known = session.loudness().is_some(),
            "game opened audio",
        );
        self.remember_seen(&identity, session.gain());
        let id = session.id();
        let mut tracked = Tracked {
            audio,
            session,
            identity,
            executable,
            ceiling,
            measurement: None,
        };
        for effect in pending {
            self.execute(&mut tracked, effect);
        }
        let notice = fresh.then(|| self.view_of(&tracked));
        self.tracked.insert(id, tracked);
        self.refresh_live_meter();
        self.publish();
        self.publish_library();
        if let Some(view) = notice {
            self.show_notice(view);
        }
    }

    /// The interface's view of one tracked session.
    fn view_of(&self, tracked: &Tracked) -> SessionView {
        let game = tracked.session.game();
        let (adjustment, profile) = self.knowledge.lock().map_or((Adjustment::NONE, None), |k| {
            (k.adjustment(game), k.profile(game))
        });
        view::session(
            &tracked.session,
            &tracked.identity.title,
            adjustment,
            profile,
            self.now(),
        )
    }

    /// Shows the launch notice, unless a full-screen game or Focus Assist means "do not disturb".
    fn show_notice(&mut self, view: SessionView) {
        if !self
            .store
            .flag(settings::LAUNCH_NOTICE, true)
            .unwrap_or(true)
        {
            return;
        }
        if stapes_win::notifications::player_is_busy() {
            tracing::info!(game = %view.title, "player is busy (full screen or do not disturb); skipping the launch notice");
            return;
        }
        if self.ui.connected() {
            self.ui.send(&ToUi::GameOpened(view));
        } else {
            self.pending_notice = Some(view);
            shell::launch_interface_for_notice();
        }
    }

    fn on_measured(&mut self, id: SessionId, result: Result<Option<Lufs>, String>) {
        let now = self.now();
        let Some(mut tracked) = self.tracked.remove(&id) else {
            return;
        };
        match result {
            Ok(Some(loudness)) => {
                tracing::info!(game = %tracked.identity.title, %loudness, "measured");
                for effect in tracked.session.on_measured(loudness, now) {
                    self.execute(&mut tracked, effect);
                }
            }
            Ok(None) => {
                tracked.measurement = None;
                tracing::info!(game = %tracked.identity.title, "not enough sound while measuring; staying behind the blind shield");
            }
            Err(error) => {
                tracked.measurement = None;
                tracing::warn!(game = %tracked.identity.title, %error, "measurement failed");
            }
        }
        self.tracked.insert(id, tracked);
        self.publish();
        self.publish_library();
    }

    fn tick(&mut self) {
        let now = self.now();
        let ids: Vec<SessionId> = self.tracked.keys().copied().collect();
        let mut changed = false;
        for id in ids {
            if let Some(mut tracked) = self.tracked.remove(&id) {
                for effect in tracked.session.tick(now) {
                    changed = true;
                    self.execute(&mut tracked, effect);
                }
                self.tracked.insert(id, tracked);
            }
        }
        if self.rescan_at.is_some_and(|at| Instant::now() >= at) {
            self.rescan_at = None;
            self.rescan_outputs();
        }
        if self.last_sweep.elapsed() >= SWEEP_EVERY {
            self.last_sweep = Instant::now();
            changed |= self.sweep_closed();
        }
        if changed {
            self.publish();
        }
    }

    /// Watches the outputs as they are now. Managed sessions carry on untouched; sessions on
    /// a new output (or opened while none existed) are picked up.
    fn rescan_outputs(&mut self) {
        let Some(rebuild) = &self.watch_sessions else {
            return;
        };
        drop(self.sessions.take());
        match rebuild() {
            Ok(watcher) => self.sessions = Some(watcher),
            Err(error) => tracing::warn!(%error, "could not watch the new audio outputs"),
        }
    }

    /// Forgets sessions whose game closed. Their journal entry stays: the game
    /// keeps Stapes' gain in the Windows mixer until Stapes restores it.
    fn sweep_closed(&mut self) -> bool {
        let closed: Vec<SessionId> = self
            .tracked
            .iter()
            .filter(|(_, tracked)| tracked.audio.is_expired())
            .map(|(id, _)| *id)
            .collect();
        for id in &closed {
            if let Some(tracked) = self.tracked.remove(id) {
                if let Some(measurement) = &tracked.measurement {
                    measurement.stop();
                }
                self.remember_seen(&tracked.identity, tracked.session.gain());
                if let Ok(mut knowledge) = self.knowledge.lock() {
                    knowledge.release_session(tracked.audio.instance_id());
                }
                tracing::info!(game = %tracked.identity.title, "game closed audio");
            }
        }
        if !closed.is_empty() {
            self.refresh_live_meter();
            self.publish_library();
        }
        !closed.is_empty()
    }

    fn execute(&self, tracked: &mut Tracked, effect: Effect) {
        match effect {
            Effect::SetGain(gain) => {
                if let Err(error) = tracked.ceiling.apply(&tracked.audio, gain) {
                    tracing::warn!(game = %tracked.identity.title, %error, "could not set the gain");
                } else {
                    tracing::debug!(game = %tracked.identity.title, %gain, "gain set");
                }
            }
            Effect::StartMeasuring => {
                tracing::info!(game = %tracked.identity.title, "unknown game: measuring behind the blind shield");
                tracked.measurement = Some(Measurement::start(
                    tracked.session.id(),
                    tracked.audio.process_id(),
                    // Capture hears the game under the player's mixer volume as well.
                    tracked.session.gain() + tracked.ceiling.decibels(),
                    tracked.session.timing().measure_for,
                    self.events.clone(),
                ));
            }
            Effect::StopMeasuring => {
                if let Some(measurement) = tracked.measurement.take() {
                    measurement.stop();
                }
            }
            Effect::SaveProfile(profile) => {
                let game = tracked.session.game();
                if let Err(error) = self.store.save_measured(game, profile.loudness) {
                    tracing::error!(game = %tracked.identity.title, %error, "could not save the profile");
                }
                if let Ok(mut knowledge) = self.knowledge.lock() {
                    knowledge.record_measured(game, profile);
                }
            }
        }
    }

    fn remember_seen(&self, identity: &GameIdentity, gain: Decibels) {
        if let Err(error) =
            self.store
                .record_seen(&identity.game, &identity.title, gain, view::now_ms())
        {
            tracing::warn!(%error, "could not record the game as seen");
        }
    }

    // ----- Interface ----------------------------------------------------------------------------

    /// A window of the interface is ready to listen: it gets the full state, and the launch
    /// notice that started the interface, if any. Sending on connect instead would race the
    /// window's page, which is still loading when the pipe opens.
    fn on_ui_hello(&mut self) {
        self.ui.send(&ToUi::Hello {
            protocol: PROTOCOL_VERSION,
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        });
        self.publish();
        if let Some(notice) = self.pending_notice.take() {
            self.ui.send(&ToUi::GameOpened(notice));
        }
    }

    /// A new interface process: its windows ask again for what they watch.
    fn on_ui_connected(&mut self) {
        tracing::info!("interface connected");
        self.watching_library = false;
        self.watching_meters = false;
        self.refresh_live_meter();
    }

    fn on_tray_open(&self) {
        if self.ui.connected() {
            self.ui.send(&ToUi::ShowPanel);
        } else {
            shell::launch_interface();
        }
    }

    fn on_tray_open_window(&self) {
        if self.ui.connected() {
            self.ui.send(&ToUi::ShowMain);
        } else {
            shell::launch_interface_for_main();
        }
    }

    fn on_command(&mut self, command: ToEngine) {
        match command {
            ToEngine::Hello { protocol } if protocol != PROTOCOL_VERSION => {
                tracing::warn!(
                    interface = protocol,
                    engine = PROTOCOL_VERSION,
                    "interface speaks another protocol version"
                );
            }
            ToEngine::Hello { .. } => self.on_ui_hello(),
            ToEngine::WatchMeters { enabled } => {
                self.watching_meters = enabled;
                self.refresh_live_meter();
            }
            ToEngine::WatchLibrary { enabled } => {
                self.watching_library = enabled;
                self.publish_library();
            }
            ToEngine::SetAdjustment { game, db } => self.set_adjustment(&game.0, db),
            ToEngine::Ignore { game } => self.set_ignored(&game.0, true),
            ToEngine::Unignore { game } => self.set_ignored(&game.0, false),
            ToEngine::Remeasure { game } => self.remeasure(&game.0),
            ToEngine::SetReference { lufs } => self.set_reference(lufs),
            ToEngine::SetMode { mode } => {
                let mode = settings::mode(mode);
                if let Err(error) = settings::save_mode(&self.store, mode) {
                    tracing::error!(%error, "could not save the mode");
                }
                tracing::info!(?mode, "mode changed");
                self.change_policy(|policy| policy.with_mode(mode));
            }
            ToEngine::SetBlindShield { db } => {
                let shield = Decibels::new(db);
                if let Err(error) = settings::save_blind_shield(&self.store, shield) {
                    tracing::error!(%error, "could not save the blind shield");
                }
                self.change_policy(|policy| policy.with_blind_shield(shield));
            }
            ToEngine::SetLaunchNotice { enabled } => {
                if let Err(error) = self.store.set_flag(settings::LAUNCH_NOTICE, enabled) {
                    tracing::error!(%error, "could not save the notice preference");
                }
                self.publish();
            }
            ToEngine::SetStartWithWindows { enabled } => {
                if let Err(error) = self.store.set_flag(settings::START_WITH_WINDOWS, enabled) {
                    tracing::error!(%error, "could not save the startup preference");
                }
                crate::sync_autostart(&self.store);
                self.publish();
            }
            other => tracing::info!(command = ?other, "command not available yet in this version"),
        }
    }

    fn set_adjustment(&mut self, key: &str, db: f32) {
        let Ok(game) = key.parse::<GameId>() else {
            tracing::warn!(key, "fine tuning for an unknown game key");
            return;
        };
        let adjustment = Adjustment::new(Decibels::new(db));
        if let Err(error) = self.store.set_adjustment(&game, adjustment) {
            tracing::error!(%error, "could not save the fine tuning");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_adjustment(&game, adjustment);
        }
        let ids: Vec<SessionId> = self
            .tracked
            .iter()
            .filter(|(_, t)| t.session.game() == &game)
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(mut tracked) = self.tracked.remove(&id) {
                for effect in tracked.session.set_adjustment(adjustment) {
                    self.execute(&mut tracked, effect);
                }
                tracing::info!(game = %tracked.identity.title, adjustment = %adjustment.get(), gain = %tracked.session.gain(), "fine tuning applied");
                self.tracked.insert(id, tracked);
            }
        }
        self.publish();
        self.publish_library();
    }

    /// "Não é um jogo" and its undo. Ignoring a game that is playing gives it back the
    /// player's own volume at once; protecting it again starts on its next session.
    fn set_ignored(&mut self, key: &str, ignored: bool) {
        let Ok(game) = key.parse::<GameId>() else {
            tracing::warn!(key, "ignore for an unknown game key");
            return;
        };
        if let Err(error) = self.store.set_ignored(&game, ignored) {
            tracing::error!(%error, "could not save the ignored game");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_ignored(&game, ignored);
        }
        if ignored {
            let ids: Vec<SessionId> = self
                .tracked
                .iter()
                .filter(|(_, t)| t.session.game() == &game)
                .map(|(id, _)| *id)
                .collect();
            for id in ids {
                if let Some(tracked) = self.tracked.remove(&id) {
                    self.let_go(&tracked);
                    tracing::info!(game = %tracked.identity.title, "ignored; the player's volume is back");
                }
            }
            self.refresh_live_meter();
        }
        self.publish();
        self.publish_library();
    }

    /// Stops managing a session and gives it back the player's own mixer volume.
    fn let_go(&self, tracked: &Tracked) {
        if let Some(measurement) = &tracked.measurement {
            measurement.stop();
        }
        if let Err(error) = tracked.ceiling.apply(&tracked.audio, Decibels::ZERO) {
            tracing::warn!(game = %tracked.identity.title, %error, "could not give the volume back");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.release_session(tracked.audio.instance_id());
        }
    }

    /// "Medir de novo": forgets this PC's measurement, so the next session measures again.
    fn remeasure(&mut self, key: &str) {
        let Ok(game) = key.parse::<GameId>() else {
            tracing::warn!(key, "remeasure for an unknown game key");
            return;
        };
        if let Err(error) = self.store.forget_measured(&game) {
            tracing::error!(%error, "could not forget the measurement");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.forget_measured(&game);
        }
        tracing::info!(%game, "measurement forgotten; measuring again next time");
        self.publish_library();
    }

    fn set_reference(&mut self, lufs: f32) {
        let reference = Reference::new(Lufs::new(lufs));
        if let Err(error) = self.store.set_reference(reference) {
            tracing::error!(%error, "could not save the reference");
        }
        self.change_policy(|policy| policy.with_reference(reference));
    }

    /// Applies new gain rules to every game, including those playing now.
    fn change_policy(&mut self, change: impl FnOnce(GainPolicy) -> GainPolicy) {
        let policy = self.knowledge.lock().ok().map(|mut knowledge| {
            let policy = change(knowledge.policy());
            knowledge.set_policy(policy);
            policy
        });
        let Some(policy) = policy else { return };
        let ids: Vec<SessionId> = self.tracked.keys().copied().collect();
        for id in ids {
            if let Some(mut tracked) = self.tracked.remove(&id) {
                for effect in tracked.session.set_policy(policy) {
                    self.execute(&mut tracked, effect);
                }
                self.tracked.insert(id, tracked);
            }
        }
        self.publish();
        self.publish_library();
    }

    fn on_meter(&self, session: SessionId, input: Lufs, output: Lufs) {
        if self.watching_meters {
            self.ui.send(&ToUi::Meter(MeterFrame {
                session: session.get(),
                input_lufs: input.get(),
                output_lufs: output.get(),
            }));
        }
    }

    /// The session the panel shows: the one opened most recently.
    fn focused(&self) -> Option<SessionId> {
        self.tracked.keys().copied().max()
    }

    /// Keeps exactly one live meter running, on the focused session, while the panel watches.
    fn refresh_live_meter(&mut self) {
        let wanted = if self.watching_meters {
            self.focused()
        } else {
            None
        };
        if self.live_meter.as_ref().map(|(id, _)| *id) == wanted {
            return;
        }
        if let Some((_, meter)) = self.live_meter.take() {
            meter.stop();
        }
        if let Some(id) = wanted
            && let Some(tracked) = self.tracked.get(&id)
        {
            self.live_meter = Some((
                id,
                LiveMeter::start(id, tracked.audio.clone(), self.events.clone()),
            ));
        }
    }

    /// Sends the full state to the interface and updates the tray icon.
    fn publish(&mut self) {
        self.update_tray();
        if !self.ui.connected() {
            return;
        }
        let now = self.now();
        let Ok(knowledge) = self.knowledge.lock() else {
            return;
        };
        let mut open: Vec<&Tracked> = self.tracked.values().collect();
        open.sort_by_key(|t| core::cmp::Reverse(t.session.id()));
        let sessions = open
            .iter()
            .map(|t| {
                let game = t.session.game();
                view::session(
                    &t.session,
                    &t.identity.title,
                    knowledge.adjustment(game),
                    knowledge.profile(game),
                    now,
                )
            })
            .collect();
        let recent = self
            .store
            .recent(RECENT_GAMES + open.len())
            .unwrap_or_default()
            .into_iter()
            .filter(|seen| !open.iter().any(|t| t.session.game() == &seen.game))
            .take(RECENT_GAMES)
            .map(|seen| {
                let adjustment = knowledge.adjustment(&seen.game);
                let profile = knowledge.profile(&seen.game);
                let policy = knowledge.policy();
                // What it opens with next time, under today's settings, as in the library.
                let gain = profile.map_or(policy.blind_shield(), |p| {
                    policy.gain_for(p.loudness, adjustment)
                });
                RecentGame {
                    source: view::source(adjustment, profile),
                    game: stapes_ipc::GameKey(seen.game.to_string()),
                    title: seen.title,
                    gain_db: gain.get(),
                    last_seen_ms: seen.last_seen_ms,
                }
            })
            .collect();
        let reference_lufs = knowledge.policy().reference().get().get();
        let settings = settings::view(&self.store, knowledge.policy());
        let steam_games = u32::try_from(knowledge.catalog_size()).unwrap_or(u32::MAX);
        drop(knowledge);
        self.ui.send(&ToUi::Snapshot(Snapshot {
            reference_lufs,
            paused_until_ms: None,
            sessions,
            recent,
            steam_games,
            settings,
        }));
    }

    /// Sends the library to the main window, if it is watching.
    fn publish_library(&mut self) {
        if !self.watching_library || !self.ui.connected() {
            return;
        }
        let covers = self.covers.get_or_insert_with(Covers::find);
        let seen = match self.store.recent(usize::MAX) {
            Ok(seen) => seen,
            Err(error) => {
                tracing::warn!(%error, "could not read the games seen; the library lists installed games only");
                Vec::new()
            }
        };
        let Ok(knowledge) = self.knowledge.lock() else {
            return;
        };
        let started = Instant::now();
        let library = library::build(knowledge.installed(), &seen, &knowledge, |app_id| {
            covers.of(app_id)
        });
        drop(knowledge);
        tracing::debug!(
            games = library.games.len(),
            ms = started.elapsed().as_secs_f64() * 1000.0,
            "library built"
        );
        self.ui.send(&ToUi::Library(library));
    }

    fn update_tray(&mut self) {
        let state = if self.tracked.is_empty() {
            TrayState::Idle
        } else {
            TrayState::Protecting
        };
        if self.tray_state != Some(state) {
            if let Some(tray) = &self.tray {
                tray.set_state(state);
            }
            self.tray_state = Some(state);
        }
    }

    // ----- Shutdown -----------------------------------------------------------------------------

    /// Puts every managed game back to the volume it had before Stapes.
    fn shutdown(mut self) {
        if let Some((_, meter)) = self.live_meter.take() {
            meter.stop();
        }
        let mut restored = 0_usize;
        for tracked in self.tracked.values() {
            if let Some(measurement) = &tracked.measurement {
                measurement.stop();
            }
            match self.store.original(&tracked.executable) {
                Ok(Some(original)) => {
                    if tracked.audio.set_amplitude(original).is_ok() {
                        let _ = self.store.forget_original(&tracked.executable);
                        restored += 1;
                    }
                }
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "could not read the volume journal"),
            }
        }
        tracing::info!(restored, "engine stopped; original volumes restored");
    }
}
