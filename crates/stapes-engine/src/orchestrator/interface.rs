//! What the interface's windows ask for, and what they and the tray icon show.

use std::time::Instant;

use stapes_core::{Adjustment, Decibels, GameId, Lufs, Reference, SessionId};
use stapes_ipc::{GameKey, MeterFrame, PROTOCOL_VERSION, SessionView, Snapshot, ToEngine, ToUi};
use stapes_store::StoreError;
use stapes_win::tray::TrayState;

use super::{Orchestrator, Watching};
use crate::knowledge::Knowledge;
use crate::measure::LiveMeter;
use crate::tracked::Tracked;
use crate::{autostart, library, settings, shell, view};

/// How many recent games the panel lists.
const RECENT_GAMES: usize = 3;

impl Orchestrator {
    /// The interface closed: nobody is watching anything.
    pub(super) fn on_ui_closed(&mut self) {
        self.watching = Watching::default();
        self.refresh_live_meter();
    }

    /// A window is ready to listen: it gets the full state, and the launch notice that started
    /// the interface, if any.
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

    pub(super) fn on_tray_open(&self) {
        if self.ui.connected() {
            self.ui.send(&ToUi::ShowPanel);
        } else {
            shell::launch_interface();
        }
    }

    pub(super) fn on_tray_open_window(&self) {
        if self.ui.connected() {
            self.ui.send(&ToUi::ShowMain);
        } else {
            shell::launch_interface_for_main();
        }
    }

    pub(super) fn on_command(&mut self, command: ToEngine) {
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
                self.watching.meters = enabled;
                self.refresh_live_meter();
            }
            ToEngine::WatchLibrary { enabled } => {
                self.watching.library = enabled;
                self.publish_library();
            }
            ToEngine::SetAdjustment { game, db } => {
                let adjustment = Adjustment::new(Decibels::new(db));
                with_game(&game, |game| self.set_adjustment(game, adjustment));
            }
            ToEngine::Ignore { game } => with_game(&game, |game| self.set_ignored(game, true)),
            ToEngine::Unignore { game } => with_game(&game, |game| self.set_ignored(game, false)),
            ToEngine::Remeasure { game } => with_game(&game, |game| self.remeasure(game)),
            ToEngine::SetReference { lufs } => {
                let reference = Reference::new(Lufs::new(lufs));
                report("reference", self.store.set_reference(reference));
                self.change_policy(|policy| policy.with_reference(reference));
            }
            ToEngine::SetMode { mode } => {
                let mode = settings::mode(mode);
                tracing::info!(?mode, "mode changed");
                report("mode", settings::save_mode(&self.store, mode));
                self.change_policy(|policy| policy.with_mode(mode));
            }
            ToEngine::SetBlindShield { db } => {
                let shield = Decibels::new(db);
                report(
                    "blind shield",
                    settings::save_blind_shield(&self.store, shield),
                );
                self.change_policy(|policy| policy.with_blind_shield(shield));
            }
            ToEngine::SetLaunchNotice { enabled } => {
                let saved = self.store.set_flag(settings::LAUNCH_NOTICE, enabled);
                report("launch notice", saved);
                self.publish();
            }
            ToEngine::SetStartWithWindows { enabled } => {
                let saved = self.store.set_flag(settings::START_WITH_WINDOWS, enabled);
                report("start with Windows", saved);
                autostart::sync(&self.store);
                self.publish();
            }
            ToEngine::Pause { .. } | ToEngine::Resume => {
                tracing::info!("pausing is not available yet in this version");
            }
        }
    }

    /// Shows the launch notice of a session, unless the player turned notices off or a
    /// full-screen game or Focus Assist means "do not disturb".
    pub(super) fn show_notice(&mut self, id: SessionId) {
        let wanted = self.store.flag(settings::LAUNCH_NOTICE, true);
        if !wanted.unwrap_or(true) {
            return;
        }
        let Some(notice) = self.view_of(id) else {
            return;
        };
        if stapes_win::notifications::player_is_busy() {
            tracing::info!(game = %notice.title, "player is busy (full screen or do not disturb); skipping the launch notice");
            return;
        }
        if self.ui.connected() {
            self.ui.send(&ToUi::GameOpened(notice));
        } else {
            self.pending_notice = Some(notice);
            shell::launch_interface_for_notice();
        }
    }

    // ----- Live meter ---------------------------------------------------------------------------

    pub(super) fn on_meter(&mut self, session: SessionId, input: Lufs, output: Lufs) {
        if !self.ui.connected() {
            // It froze and was disconnected, without closing.
            self.on_ui_closed();
        } else if self.watching.meters {
            self.ui.send(&ToUi::Meter(MeterFrame {
                session: session.get(),
                input_lufs: input.get(),
                output_lufs: output.get(),
            }));
        }
    }

    /// Keeps exactly one live meter running while a window watches, on the session the panel
    /// shows: the one opened most recently.
    pub(super) fn refresh_live_meter(&mut self) {
        let wanted = if self.watching.meters {
            self.tracked.keys().copied().max()
        } else {
            None
        };
        if self.live_meter.as_ref().map(|(id, _)| *id) == wanted {
            return;
        }
        tracing::debug!(running = wanted.is_some(), "live meter");
        self.live_meter = wanted.and_then(|id| {
            let audio = self.tracked.get(&id)?.audio().clone();
            Some((id, LiveMeter::start(id, audio, self.events.clone())))
        });
    }

    // ----- State --------------------------------------------------------------------------------

    /// Sends the full state to the interface and updates the tray icon.
    pub(super) fn publish(&mut self) {
        self.update_tray();
        if !self.ui.connected() {
            return;
        }
        let Ok(knowledge) = self.knowledge.lock() else {
            return;
        };
        let snapshot = self.snapshot(&knowledge);
        drop(knowledge);
        self.ui.send(&ToUi::Snapshot(snapshot));
    }

    fn snapshot(&self, knowledge: &Knowledge) -> Snapshot {
        let mut open: Vec<&Tracked> = self.tracked.values().collect();
        open.sort_by_key(|tracked| core::cmp::Reverse(tracked.session.id()));
        let is_open = |game: &GameId| open.iter().any(|tracked| tracked.session.game() == game);
        let recent = self
            .store
            .recent(RECENT_GAMES + open.len())
            .unwrap_or_default()
            .iter()
            .filter(|seen| !is_open(&seen.game))
            .take(RECENT_GAMES)
            .map(|seen| view::recent(seen, knowledge, self.artwork.of(&seen.game)))
            .collect();
        Snapshot {
            reference_lufs: knowledge.policy().reference().get().get(),
            paused_until_ms: None,
            sessions: open
                .iter()
                .map(|tracked| self.session_view(tracked, knowledge))
                .collect(),
            recent,
            steam_games: u32::try_from(knowledge.installed().len()).unwrap_or(u32::MAX),
            settings: settings::view(&self.store, knowledge.policy()),
        }
    }

    fn view_of(&self, id: SessionId) -> Option<SessionView> {
        let knowledge = self.knowledge.lock().ok()?;
        Some(self.session_view(self.tracked.get(&id)?, &knowledge))
    }

    /// An open game as the interface draws it.
    fn session_view(&self, tracked: &Tracked, knowledge: &Knowledge) -> SessionView {
        let game = tracked.session.game();
        view::session(
            &tracked.session,
            &tracked.identity.title,
            knowledge.adjustment(game),
            knowledge.profile(game),
            tracked.heard,
            self.artwork.of(game),
        )
    }

    /// Sends the library to the main window, if it is watching.
    pub(super) fn publish_library(&mut self) {
        if !self.watching.library || !self.ui.connected() {
            return;
        }
        let seen = self.store.recent(usize::MAX).unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read the games seen; the library lists installed games only");
            Vec::new()
        });
        let Ok(knowledge) = self.knowledge.lock() else {
            return;
        };
        let started = Instant::now();
        let library = library::build(knowledge.installed(), &seen, &knowledge, |game| {
            self.artwork.of(game)
        });
        drop(knowledge);
        tracing::debug!(
            games = library.games.len(),
            ms = started.elapsed().as_secs_f64() * 1000.0,
            "library built"
        );
        self.ui.send(&ToUi::Library(library));
    }

    pub(super) fn update_tray(&mut self) {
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
}

/// Runs a command on the game it names, or logs a key that names none.
fn with_game(key: &GameKey, run: impl FnOnce(&GameId)) {
    if let Ok(game) = key.0.parse() {
        run(&game);
    } else {
        tracing::warn!(key = key.0, "ignoring a command for an unknown game key");
    }
}

/// Logs a preference that could not be saved. It still applies until the engine stops.
fn report(preference: &str, saved: Result<(), StoreError>) {
    if let Err(error) = saved {
        tracing::error!(preference, %error, "could not save a preference");
    }
}
