//! Games opening, being measured, changing and closing.

use std::collections::HashMap;
use std::time::Duration;

use stapes_audio_win::{ChangedBy, VolumeChange};
use stapes_core::{Adjustment, Decibels, GainPolicy, GameId, Lufs, Session, SessionId};

use super::Orchestrator;
use crate::events::Opened;
use crate::knowledge::GameIdentity;
use crate::tracked::Tracked;
use crate::view;

impl Orchestrator {
    pub(super) fn on_opened(&mut self, opened: Opened) {
        tracing::info!(
            game = %opened.identity.title,
            gain = %opened.session.gain(),
            latency_ms = opened.latency.as_secs_f64() * 1000.0,
            known = opened.session.loudness().is_some(),
            "game opened audio",
        );
        let fresh = opened.fresh;
        let tracked = Tracked::new(opened, self.events.clone());
        self.remember_volume(&tracked);
        self.remember_seen(&tracked.identity);
        let id = tracked.session.id();
        // Its voice chat may open later, and it is still the same game.
        let game_just_opened = fresh && self.sessions_of(tracked.session.game()).next().is_none();
        self.tracked.insert(id, tracked);
        self.refresh_listening();
        self.publish();
        self.publish_library();
        if game_just_opened {
            self.show_notice(id);
        }
    }

    /// A game Stapes leaves alone opened: the library still shows when it was last played.
    pub(super) fn on_opened_ignored(&mut self, identity: &GameIdentity) {
        self.remember_seen(identity);
        self.publish_library();
    }

    /// Someone other than Stapes changed a session's volume: the player or the game itself.
    pub(super) fn on_volume_changed(&mut self, id: SessionId, change: VolumeChange) {
        if let Some(tracked) = self.tracked.get_mut(&id) {
            tracked.on_volume_changed(change);
        }
    }

    /// Records the volumes that changed since the last check, and measures from them. Once per
    /// check is enough: a slider being dragged changes dozens of times a second.
    pub(super) fn settle_volumes(&mut self) {
        let mut open = std::mem::take(&mut self.tracked);
        for tracked in open.values_mut() {
            let Some(by) = tracked.take_unrecorded() else {
                continue;
            };
            if by == ChangedBy::Mixer {
                let (game, slider) = (&tracked.identity.title, tracked.slider().shown());
                tracing::info!(%game, slider, "the player moved the game's slider in the mixer");
            }
            self.remember_volume(tracked);
        }
        self.tracked = open;
        self.refresh_listening();
    }

    /// A measurement heard a little more of the game: the windows show its progress.
    pub(super) fn on_heard(&mut self, game: &GameId, audible: Duration) {
        if let Some(running) = self.measurements.get_mut(game) {
            running.heard = audible;
            self.publish();
        }
    }

    /// A game was measured: its sessions glide to their volume, and it opens there from now on.
    pub(super) fn on_measured(&mut self, game: &GameId, loudness: Lufs) {
        if self.measurements.remove(game).is_none() {
            // It was no longer wanted: the player said never to turn the game down.
            return;
        }
        tracing::info!(%game, %loudness, "measured");
        if let Err(error) = self.store.save_measured(game, loudness) {
            tracing::error!(%game, %error, "could not save the measurement");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.record_measured(game, loudness);
        }
        let now = self.now();
        for tracked in self.tracked.values_mut() {
            if tracked.session.game() == game {
                tracked.session.on_measured(loudness, now);
            }
        }
        self.publish();
        self.publish_library();
    }

    fn sessions_of(&self, game: &GameId) -> impl Iterator<Item = &Tracked> {
        self.tracked
            .values()
            .filter(move |tracked| tracked.session.game() == game)
    }

    /// Applies a change to the sessions of one game, or of every game, and sets the gains it
    /// answers with. Returns whether anything changed.
    pub(super) fn change_sessions(
        &mut self,
        game: Option<&GameId>,
        change: impl Fn(&mut Session) -> Option<Decibels>,
    ) -> bool {
        let mut changed = false;
        // Out of `self` while it records their volumes.
        let mut open = std::mem::take(&mut self.tracked);
        for tracked in open.values_mut() {
            if game.is_some_and(|game| tracked.session.game() != game) {
                continue;
            }
            let phase = tracked.session.phase();
            let gain = change(&mut tracked.session);
            changed |= gain.is_some() || tracked.session.phase() != phase;
            if let Some(gain) = gain {
                self.set_gain(tracked, gain);
            }
        }
        self.tracked = open;
        changed
    }

    fn set_gain(&self, tracked: &mut Tracked, gain: Decibels) {
        if let Err(error) = tracked.set_gain(gain) {
            tracing::warn!(game = %tracked.identity.title, %error, "could not set the gain");
            return;
        }
        tracing::debug!(game = %tracked.identity.title, %gain, "gain set");
        self.remember_volume(tracked);
    }

    /// Lets go of the sessions with nothing left to manage. Returns whether there were any.
    pub(super) fn sweep(&mut self) -> bool {
        let gone = self.release(Tracked::is_done);
        if gone {
            self.refresh_listening();
            self.publish_library();
        }
        gone
    }

    /// Lets go of the sessions `picked` chooses. Returns whether there were any.
    fn release(&mut self, picked: impl Fn(&Tracked) -> bool) -> bool {
        let (released, open): (HashMap<_, _>, _) = std::mem::take(&mut self.tracked)
            .into_iter()
            .partition(|(_, tracked)| picked(tracked));
        self.tracked = open;
        for tracked in released.values() {
            let game = &tracked.identity.title;
            if tracked.is_leaving() {
                tracing::info!(%game, "not a game: let go at its own volume");
            } else {
                tracing::info!(%game, "game closed audio");
                self.remember_seen(&tracked.identity);
            }
            self.let_go(tracked);
        }
        !released.is_empty()
    }

    /// Stops managing a session and puts the player's own volume back in the mixer (ADR 0010).
    pub(super) fn let_go(&self, tracked: &Tracked) {
        if let Err(error) = tracked.give_back() {
            tracing::warn!(game = %tracked.identity.title, %error, "could not give the volume back");
        }
        self.remember_volume(tracked);
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.release_session(tracked.audio().instance_id());
        }
    }

    /// Writes the game's volumes to the journal: in memory for the fast path, and on disk in
    /// case the engine is killed.
    fn remember_volume(&self, tracked: &Tracked) {
        let volume = tracked.audio().volume_id();
        let (ceiling, shown) = (tracked.slider().ceiling(), tracked.slider().shown());
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.remember_volume(volume, ceiling, shown);
        }
        if let Err(error) = self.store.record_volume(volume, ceiling.get(), shown) {
            tracing::error!(game = %tracked.identity.title, %error, "could not record the game's volume");
        }
    }

    fn remember_seen(&self, identity: &GameIdentity) {
        let GameIdentity { game, title } = identity;
        if let Err(error) = self.store.record_seen(game, title, view::now_ms()) {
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

    /// "Desligar a proteção" and "Ligar a proteção". If the game is open, it glides to its new
    /// volume; from its next opening on, Stapes does not touch an ignored game at all.
    pub(super) fn set_ignored(&mut self, game: &GameId, ignored: bool) {
        if let Err(error) = self.store.set_ignored(game, ignored) {
            tracing::error!(%error, "could not save the ignored game");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_ignored(game, ignored);
        }
        tracing::info!(%game, ignored, "the player chose whether this game may be turned down");
        let now = self.now();
        self.change_sessions(Some(game), |session| {
            if ignored {
                session.ignore(now);
                return None;
            }
            session.protect(now)
        });
        if !ignored {
            // Takes over the sessions it opened while it was ignored.
            self.outputs.rescan();
        }
        self.refresh_listening();
        self.publish();
        self.publish_library();
    }

    /// "Não é um jogo" and "É um jogo". An open program glides back to its own volume and is let
    /// go; from its next opening on, Stapes does not touch it or remember it was opened.
    pub(super) fn set_is_game(&mut self, game: &GameId, is_game: bool) {
        if let Err(error) = self.store.set_is_game(game, is_game) {
            tracing::error!(%error, "could not save whether this is a game");
        }
        if let Ok(mut knowledge) = self.knowledge.lock() {
            knowledge.set_is_game(game, is_game);
        }
        tracing::info!(%game, is_game, "the player said whether this is a game");
        if is_game {
            // Takes over the sessions it has open, even one still on its way out.
            self.release(|tracked| tracked.is_leaving() && tracked.session.game() == game);
            self.outputs.rescan();
        } else {
            let now = self.now();
            for tracked in self.tracked.values_mut() {
                if tracked.session.game() == game {
                    tracked.leave(now);
                }
            }
        }
        self.refresh_listening();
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
