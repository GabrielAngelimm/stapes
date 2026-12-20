//! What the engine listens to: games that have to be measured, and the one the panel meters.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use stapes_core::{GameId, Phase};

use super::Orchestrator;
use crate::measure::{LiveMeter, Measurement, Plan};
use crate::tracked::Tracked;

/// A game being measured.
pub(super) struct Listening {
    plan: Plan,
    /// How much audible sound was heard so far.
    pub(super) heard: Duration,
    _measurement: Measurement,
}

impl Orchestrator {
    /// The open games, the most recently opened first, each by its main session: the first it
    /// opened. A game can have others, like its voice chat.
    pub(super) fn playing(&self) -> Vec<&Tracked> {
        let mut sessions: Vec<&Tracked> = self.tracked.values().collect();
        sessions.sort_by_key(|tracked| tracked.session.id());
        let mut seen = HashSet::new();
        sessions.retain(|tracked| !tracked.is_leaving() && seen.insert(tracked.session.game()));
        sessions.reverse();
        sessions
    }

    /// Starts and stops listening so that exactly what is needed runs: one measurement per
    /// game that has to be measured, and one live meter while a window watches.
    pub(super) fn refresh_listening(&mut self) {
        self.refresh_measurements();
        self.refresh_live_meter();
    }

    fn refresh_measurements(&mut self) {
        let mut wanted = self.to_measure();
        // A game whose volume changed starts over: what was heard so far was at another one.
        self.measurements
            .retain(|game, running| wanted.get(game) == Some(&running.plan));
        wanted.retain(|game, _| !self.measurements.contains_key(game));
        for (game, plan) in wanted {
            tracing::info!(%game, "unknown game: measuring behind the blind shield");
            let measurement = Measurement::start(game.clone(), plan, self.events.clone());
            let running = Listening {
                plan,
                heard: Duration::ZERO,
                _measurement: measurement,
            };
            self.measurements.insert(game, running);
        }
    }

    /// The games with a session waiting for a measurement, and how to measure each. The capture
    /// hears the whole game, which is mostly its main session, so that is the one it goes by.
    fn to_measure(&self) -> HashMap<GameId, Plan> {
        let waiting: HashSet<&GameId> = self
            .tracked
            .values()
            .filter(|tracked| tracked.session.phase() == Phase::Measuring)
            .map(|tracked| tracked.session.game())
            .collect();
        self.playing()
            .into_iter()
            .filter(|main| waiting.contains(main.session.game()))
            .map(|main| (main.session.game().clone(), main.measurement_plan()))
            .collect()
    }

    /// The live meter runs on the game the panel shows: the one opened most recently.
    fn refresh_live_meter(&mut self) {
        let wanted = match self.playing().first() {
            Some(game) if self.watching.meters => Some((game.session.id(), game.audio().clone())),
            _ => None,
        };
        let running = self.live_meter.as_ref().map(|(id, _)| *id);
        if running == wanted.as_ref().map(|(id, _)| *id) {
            return;
        }
        tracing::debug!(running = wanted.is_some(), "live meter");
        self.live_meter =
            wanted.map(|(id, audio)| (id, LiveMeter::start(id, audio, self.events.clone())));
    }
}
