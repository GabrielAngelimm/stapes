//! What the engine listens to: games that have to be measured, and the one the panel meters.
//! A game that is both is heard once, for both.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::time::Duration;

use stapes_core::{GameId, SessionId};

use super::Orchestrator;
use crate::listener::Listener;
use crate::tracked::Tracked;
use crate::{live_meter, measure};

/// A game being measured.
pub(super) struct Listening {
    /// The session it is measured through.
    session: SessionId,
    /// Whether that is not the game itself, but a program that comes with it.
    pub(super) is_helper: bool,
    /// How much audible sound was heard so far.
    pub(super) heard: Duration,
    /// `None` once there is nothing more to hear from it.
    pub(super) listener: Option<Listener>,
}

impl Orchestrator {
    /// The open games, each by its main session: the first one the game itself opened. There
    /// can be others, like its voice chat or its launcher's.
    ///
    /// The ones Stapes protects come first, and then the most recently opened: whoever shows
    /// only one game shows the first.
    pub(super) fn playing(&self) -> Vec<&Tracked> {
        let mut sessions: Vec<_> = self.open.values().filter(|t| !t.is_leaving()).collect();
        sessions.sort_by_key(|open| (open.identity.is_helper, open.session.id()));
        let mut seen = HashSet::new();
        sessions.retain(|open| seen.insert(open.session.game()));
        sessions.sort_by_key(|open| (open.session.is_ignored(), Reverse(open.session.id())));
        sessions
    }

    /// Starts and stops listening so that exactly what is needed runs: one measurement per
    /// game that has to be measured, and one live meter while a window watches.
    pub(super) fn refresh_listening(&mut self) {
        self.refresh_measurements();
        self.refresh_live_meter();
    }

    /// The capture hears the whole game, so it takes only its main session to measure it.
    fn refresh_measurements(&mut self) {
        let mut listening = std::mem::take(&mut self.measurements);
        let measurements = self
            .playing()
            .into_iter()
            .filter(|main| main.session.needs_measuring())
            .filter_map(|main| {
                let game = main.session.game();
                let running = listening
                    .remove(game)
                    .filter(|running| running.session == main.session.id());
                Some((game.clone(), running.or_else(|| self.measure(main))?))
            })
            .collect();
        self.measurements = measurements;
    }

    /// The game being measured through `session`, if one still is: the player may have said
    /// never to turn it down, or it may have opened after its launcher, which is not measured
    /// any more.
    pub(super) fn measured_through(
        &mut self,
        session: SessionId,
    ) -> Option<(&GameId, &mut Listening)> {
        self.measurements
            .iter_mut()
            .find(|(_, listening)| listening.session == session)
    }

    fn measure(&self, main: &Tracked) -> Option<Listening> {
        let game = main.session.game();
        tracing::info!(%game, known = main.session.reading().is_some(), "measuring");
        let listener = measure::start(
            &self.captures,
            main.session.id(),
            main.audio().clone(),
            main.session.reading(),
            main.session.timing().measure_for,
            self.events.clone(),
        )
        .inspect_err(|error| tracing::error!(%game, %error, "cannot measure the game"))
        .ok()?;
        Some(Listening {
            session: main.session.id(),
            is_helper: main.identity.is_helper,
            heard: Duration::ZERO,
            listener: Some(listener),
        })
    }

    /// The live meter runs on the game the panel shows.
    fn refresh_live_meter(&mut self) {
        let playing = self.playing();
        let wanted = playing.first().filter(|_| self.watching.meters);
        let running = self.live_meter.as_ref().map(|(session, _)| *session);
        if running == wanted.map(|open| open.session.id()) {
            return;
        }
        let live_meter = wanted.and_then(|open| {
            let session = open.session.id();
            live_meter::start(
                &self.captures,
                session,
                open.audio().clone(),
                self.events.clone(),
            )
            .inspect_err(|error| tracing::error!(%error, "no live meter"))
            .ok()
            .map(|listener| (session, listener))
        });
        tracing::debug!(running = live_meter.is_some(), "live meter");
        self.live_meter = live_meter;
    }
}
