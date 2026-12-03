//! Games opening, being measured, changing and closing.

use std::time::Duration;

use stapes_core::{Adjustment, Effect, GainPolicy, GameId, Lufs, Session, SessionId};

use super::Orchestrator;
use crate::events::Opened;
use crate::tracked::Tracked;
use crate::view;

impl Orchestrator {
    pub(super) fn on_opened(&mut self, mut opened: Opened) {
        let pending = std::mem::take(&mut opened.pending);
        let fresh = opened.fresh;
        tracing::info!(
            game = %opened.identity.title,
            gain = %opened.session.gain(),
            latency_ms = opened.latency.as_secs_f64() * 1000.0,
            known = opened.session.loudness().is_some(),
            "game opened audio",
        );
        let mut tracked = Tracked::new(opened);
        self.remember_volume(&tracked);
        self.remember_seen(&tracked);
        for effect in pending {
            self.execute(&mut tracked, effect);
        }
        let id = tracked.session.id();
        self.tracked.insert(id, tracked);
        self.refresh_live_meter();
        self.publish();
        self.publish_library();
        if fresh {
            self.show_notice(id);
        }
    }

    /// A measurement heard a little more of the game: the windows show its progress.
    pub(super) fn on_heard(&mut self, id: SessionId, audible: Duration) {
        if let Some(tracked) = self.tracked.get_mut(&id) {
            tracked.heard = audible;
            self.publish();
        }
    }

    pub(super) fn on_measured(&mut self, id: SessionId, result: Result<Option<Lufs>, String>) {
        let now = self.now();
        let Some(mut tracked) = self.tracked.remove(&id) else {
            return;
        };
        let game = tracked.identity.title.clone();
        match result {
            Ok(Some(loudness)) => {
                tracing::info!(%game, %loudness, "measured");
                for effect in tracked.session.on_measured(loudness, now) {
                    self.execute(&mut tracked, effect);
                }
            }
            Ok(None) => {
                tracked.stop_measuring();
                tracing::info!(%game, "not enough sound while measuring; staying behind the blind shield");
            }
            Err(error) => {
                tracked.stop_measuring();
                tracing::warn!(%game, %error, "measurement failed");
            }
        }
        self.tracked.insert(id, tracked);
        self.publish();
        self.publish_library();
    }

    /// Applies a change to the sessions of one game, or of every game, and executes what it
    /// asks for. Returns whether it asked for anything.
    pub(super) fn change_sessions(
        &mut self,
        game: Option<&GameId>,
        change: impl Fn(&mut Session) -> Vec<Effect>,
    ) -> bool {
        let mut changed = false;
        // Out of `self` while it executes their effects.
        let mut open = std::mem::take(&mut self.tracked);
        for tracked in open.values_mut() {
            if game.is_some_and(|game| tracked.session.game() != game) {
                continue;
            }
            for effect in change(&mut tracked.session) {
                changed = true;
                self.execute(tracked, effect);
            }
        }
        self.tracked = open;
        changed
    }

    fn execute(&self, tracked: &mut Tracked, effect: Effect) {
        match effect {
            Effect::SetGain(gain) => {
                if let Err(error) = tracked.set_gain(gain) {
                    tracing::warn!(game = %tracked.identity.title, %error, "could not set the gain");
                } else {
                    tracing::debug!(game = %tracked.identity.title, %gain, "gain set");
                    self.remember_volume(tracked);
                }
            }
            Effect::StartMeasuring => {
                tracing::info!(game = %tracked.identity.title, "unknown game: measuring behind the blind shield");
                tracked.start_measuring(self.events.clone());
            }
            Effect::StopMeasuring => tracked.stop_measuring(),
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

    /// Notices games whose slider the player moved in the Windows mixer.
    pub(super) fn follow_player(&mut self) {
        let mut open = std::mem::take(&mut self.tracked);
        for tracked in open.values_mut().filter(|tracked| !tracked.is_closed()) {
            if !tracked.follow_player() {
                continue;
            }
            tracing::info!(game = %tracked.identity.title, "the player moved the game's slider in the mixer");
            self.remember_volume(tracked);
            if tracked.is_measuring() {
                // What was heard so far was at another volume.
                tracked.start_measuring(self.events.clone());
            }
        }
        self.tracked = open;
    }

    /// Lets go of sessions whose game closed. Returns whether there were any.
    pub(super) fn sweep_closed(&mut self) -> bool {
        let closed = self.take_sessions(Tracked::is_closed);
        if closed.is_empty() {
            return false;
        }
        for tracked in closed {
            tracing::info!(game = %tracked.identity.title, "game closed audio");
            self.remember_seen(&tracked);
            self.let_go(tracked);
        }
        self.refresh_live_meter();
        self.publish_library();
        true
    }

    /// Takes the sessions `wanted` picks out of management.
    fn take_sessions(&mut self, wanted: impl Fn(&Tracked) -> bool) -> Vec<Tracked> {
        let (taken, kept) = std::mem::take(&mut self.tracked)
            .into_iter()
            .partition(|(_, tracked)| wanted(tracked));
        self.tracked = kept;
        taken.into_values().collect()
    }

    /// Stops managing a session and puts the player's own volume back in the mixer (ADR 0010).
    pub(super) fn let_go(&self, mut tracked: Tracked) {
        if let Err(error) = tracked.give_back() {
            tracing::warn!(game = %tracked.identity.title, %error, "could not give the volume back");
        }
        self.remember_volume(&tracked);
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.release_session(tracked.audio().instance_id());
        }
    }

    /// Writes the game's volumes to the journal: in memory for the fast path, and on disk in
    /// case the engine is killed.
    fn remember_volume(&self, tracked: &Tracked) {
        let (ceiling, shown) = tracked.volumes();
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.remember_volume(&tracked.executable, ceiling, shown);
        }
        if let Err(error) = self
            .store
            .record_volume(&tracked.executable, ceiling.get(), shown)
        {
            tracing::error!(game = %tracked.identity.title, %error, "could not record the game's volume");
        }
    }

    fn remember_seen(&self, tracked: &Tracked) {
        let game = tracked.session.game();
        if let Err(error) = self
            .store
            .record_seen(game, &tracked.identity.title, view::now_ms())
        {
            tracing::warn!(%error, "could not record the game as seen");
        }
    }

    // ----- What the player changes --------------------------------------------------------------

    pub(super) fn set_adjustment(&mut self, game: &GameId, adjustment: Adjustment) {
        if let Err(error) = self.store.set_adjustment(game, adjustment) {
            tracing::error!(%error, "could not save the fine tuning");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_adjustment(game, adjustment);
        }
        tracing::info!(%game, adjustment = %adjustment.get(), "fine tuning changed");
        self.change_sessions(Some(game), |session| session.set_adjustment(adjustment));
        self.publish();
        self.publish_library();
    }

    /// "Não é um jogo" and its undo. Ignoring a game that is playing gives it back the
    /// player's own volume at once; protecting it again starts on its next session.
    pub(super) fn set_ignored(&mut self, game: &GameId, ignored: bool) {
        if let Err(error) = self.store.set_ignored(game, ignored) {
            tracing::error!(%error, "could not save the ignored game");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_ignored(game, ignored);
        }
        tracing::info!(%game, ignored, "the player chose whether Stapes manages this game");
        if ignored {
            for tracked in self.take_sessions(|tracked| tracked.session.game() == game) {
                self.let_go(tracked);
            }
            self.refresh_live_meter();
        }
        self.publish();
        self.publish_library();
    }

    /// "Medir de novo": forgets this PC's measurement, so the next session measures again.
    pub(super) fn remeasure(&mut self, game: &GameId) {
        if let Err(error) = self.store.forget_measured(game) {
            tracing::error!(%error, "could not forget the measurement");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.forget_measured(game);
        }
        tracing::info!(%game, "measurement forgotten; measuring again next time");
        self.publish();
        self.publish_library();
    }

    /// Applies new gain rules to every game, including those playing now.
    pub(super) fn change_policy(&mut self, change: impl FnOnce(GainPolicy) -> GainPolicy) {
        let policy = {
            let Ok(mut knowledge) = self.knowledge.lock() else {
                return;
            };
            let policy = change(knowledge.policy());
            knowledge.set_policy(policy);
            policy
        };
        self.change_sessions(None, |session| session.set_policy(policy));
        self.publish();
        self.publish_library();
    }
}
