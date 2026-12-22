//! What the interface's windows ask for, and what they and the tray icon show.

use std::time::{Duration, Instant};

use stapes_core::{Adjustment, Decibels, GameId, Lufs, SessionId};
use stapes_ipc::{GameKey, MeterFrame, PROTOCOL_VERSION, SessionView, Snapshot, ToEngine, ToUi};
use stapes_win::notifications;
use stapes_win::tray::TrayState;

use super::Orchestrator;
use crate::knowledge::Knowledge;
use crate::settings::{self, Switch};
use crate::shell::View;
use crate::tracked::Tracked;
use crate::{autostart, library, view};

/// How many recent games the panel lists.
const RECENT_GAMES: usize = 3;
/// How long a notice is still news. The interface takes about a second to start.
const NOTICE_LASTS: Duration = Duration::from_secs(10);

/// What the interface's windows want to keep receiving.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Watching {
    /// The state goes to every window that understands it.
    version: Version,
    pub(super) meters: bool,
    pub(super) library: bool,
}

/// Which Stapes the interface is from, by its hello.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Version {
    /// It has not said yet.
    #[default]
    Unknown,
    /// The same as this one.
    Same,
    /// What it asks for may mean something else there. It only gets to know that.
    Another,
}

/// A game that opened while the interface was not running.
pub(super) struct Notice {
    opened: SessionView,
    since: Instant,
}

impl Orchestrator {
    pub(super) fn on_command(&mut self, command: ToEngine) {
        match command {
            ToEngine::Hello { protocol } => self.on_ui_hello(protocol),
            _ if self.watching.version == Version::Another => {}
            ToEngine::WatchMeters { enabled } => {
                self.watching.meters = enabled;
                self.refresh_listening();
            }
            ToEngine::WatchLibrary { enabled } => self.watch_library(enabled),
            ToEngine::SetAdjustment { game, db } => {
                let adjustment = Adjustment::new(Decibels::new(db));
                with_game(&game, |game| self.set_adjustment(game, adjustment));
            }
            ToEngine::Ignore { game } => with_game(&game, |game| self.set_ignored(game, true)),
            ToEngine::Protect { game } => with_game(&game, |game| self.set_ignored(game, false)),
            ToEngine::NotAGame { game } => with_game(&game, |game| self.set_is_game(game, false)),
            ToEngine::IsAGame { game } => with_game(&game, |game| self.set_is_game(game, true)),
            ToEngine::Remeasure { game } => with_game(&game, |game| self.remeasure(game)),
            ToEngine::SetReference { lufs } => self.set_reference(Lufs::new(lufs)),
            ToEngine::SetBlindShield { db } => self.set_blind_shield(Decibels::new(db)),
            ToEngine::SetLaunchNotice { enabled } => self.turn(Switch::LaunchNotice, enabled),
            ToEngine::SetStartWithWindows { enabled } => {
                self.turn(Switch::StartWithWindows, enabled);
            }
        }
    }

    /// A window is ready to listen: it gets the full state, and the notice that started the
    /// interface, if any.
    fn on_ui_hello(&mut self, protocol: u16) {
        self.ui.greet();
        if protocol != PROTOCOL_VERSION {
            tracing::warn!(protocol, "the interface is from another version of Stapes");
            self.watching.version = Version::Another;
            return;
        }
        self.watching.version = Version::Same;
        self.publish();
        if let Some(notice) = self.notice.take()
            && notice.since.elapsed() < NOTICE_LASTS
        {
            self.ui.send(&ToUi::GameOpened(notice.opened));
        }
    }

    /// The interface closed: nobody is watching anything.
    pub(super) fn on_ui_closed(&mut self) {
        self.watching = Watching::default();
        self.refresh_listening();
    }

    /// Asks the interface for a window, or starts it on that one.
    pub(super) fn show(&self, request: &ToUi, view: View) {
        if self.ui.is_connected() {
            self.ui.send(request);
        } else {
            self.interface.open(view);
        }
    }

    /// Shows the launch notice of a session, unless the player turned notices off or is not to
    /// be disturbed.
    pub(super) fn show_notice(&mut self, id: SessionId) {
        if !Switch::LaunchNotice.is_on(&self.records.store) {
            return;
        }
        if notifications::player_is_busy() {
            tracing::info!("the player is busy; no launch notice");
            return;
        }
        let Some(open) = self.open.get(&id) else {
            return;
        };
        let mut opened = self.view_of(open, &self.records.knowledge.lock());
        opened.art = self.artwork.of(&opened.game);
        if self.ui.is_connected() {
            self.ui.send(&ToUi::GameOpened(opened));
        } else {
            let since = Instant::now();
            self.notice = Some(Notice { opened, since });
            self.interface.open(View::Notice);
        }
    }

    pub(super) fn on_meter(&mut self, session: SessionId, input: Lufs, output: Lufs) {
        if !self.ui.is_connected() {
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

    /// Sends the full state to the interface and updates the tray icon.
    pub(super) fn publish(&mut self) {
        self.update_tray();
        if self.watching.version == Version::Same && self.ui.is_connected() {
            let snapshot = self.snapshot();
            self.ui.send(&ToUi::Snapshot(snapshot));
        }
    }

    /// Like [`publish`](Self::publish), after something the library shows changed too. The
    /// library goes first: for a window, an open game with a measurement the library does not
    /// have is one to be measured again the next time.
    pub(super) fn publish_all(&mut self) {
        self.publish_library();
        self.publish();
    }

    fn snapshot(&mut self) -> Snapshot {
        let policy = self.records.knowledge.lock().policy();
        let mut settings = settings::view(&self.records.store, policy);
        settings.start_with_windows &= self.is_development || !autostart::is_blocked();
        let seen = self.records.recent();

        let playing = self.playing();
        let is_open = |game: &GameId| playing.iter().any(|open| open.session.game() == game);
        let knowledge = self.records.knowledge.lock();
        let sessions = playing.iter().map(|open| self.view_of(open, &knowledge));
        let recent = seen
            .iter()
            .filter(|seen| !is_open(&seen.game) && !knowledge.is_left_alone(&seen.game))
            .take(RECENT_GAMES)
            .map(|seen| view::recent(seen, &knowledge));
        let mut snapshot = Snapshot {
            reference_lufs: policy.reference().get().get(),
            sessions: sessions.collect(),
            recent: recent.collect(),
            steam_games: u32::try_from(knowledge.catalog().games().len()).unwrap_or(u32::MAX),
            settings,
        };
        drop(knowledge);

        for open in &mut snapshot.sessions {
            open.art = self.artwork.of(&open.game);
        }
        for recent in &mut snapshot.recent {
            recent.art = self.artwork.of(&recent.game);
        }
        snapshot
    }

    /// An open game as the interface draws it, still without images.
    fn view_of(&self, open: &Tracked, knowledge: &Knowledge) -> SessionView {
        let game = open.session.game();
        let heard = self.measurements.get(game).map(|running| running.heard);
        view::session(
            &open.session,
            &open.identity.title,
            knowledge.adjustment(game),
            heard.unwrap_or_default(),
        )
    }

    /// The main window opened or closed. Whatever Steam changed since the last time is looked
    /// up again, and meanwhile the window shows what is known.
    fn watch_library(&mut self, enabled: bool) {
        self.watching.library = enabled;
        if enabled {
            self.artwork.forget();
            self.read_library();
            self.publish_library();
        }
    }

    /// Sends the library to the main window, if it is watching.
    pub(super) fn publish_library(&mut self) {
        if !self.watching.library || !self.ui.is_connected() {
            return;
        }
        let seen = self.records.recent();
        let mut library = library::build(&self.records.knowledge.lock(), &seen);
        for game in &mut library.games {
            game.art = self.artwork.of(&game.game);
        }
        self.ui.send(&ToUi::Library(library));
    }

    fn update_tray(&mut self) {
        let playing = self.playing();
        let protected = playing.iter().filter(|open| !open.session.is_ignored());
        let games: Vec<_> = protected.map(|open| open.identity.title.clone()).collect();
        let state = if games.is_empty() {
            TrayState::Idle
        } else {
            TrayState::Protecting(games)
        };
        if self.tray_state != state {
            if let Some(tray) = &self.tray {
                tray.set_state(state.clone());
            }
            self.tray_state = state;
        }
    }
}

/// Runs a command on the game it names, or logs a key that names none.
fn with_game(key: &GameKey, run: impl FnOnce(&GameId)) {
    let Ok(game) = key.0.parse() else {
        tracing::warn!(key = key.0, "ignoring a command for an unknown game key");
        return;
    };
    run(&game);
}
