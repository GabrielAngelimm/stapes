//! What the player changes.

use stapes_core::{Adjustment, Decibels, GainPolicy, GameId, Lufs, Reference};

use super::Orchestrator;
use crate::autostart;
use crate::records::report;
use crate::settings::Switch;

impl Orchestrator {
    pub(super) fn set_adjustment(&mut self, game: &GameId, adjustment: Adjustment) {
        tracing::info!(%game, adjustment = %adjustment.get(), "fine tuning changed");
        self.records.set_adjustment(game, adjustment);
        self.change_sessions(Some(game), |session| session.set_adjustment(adjustment));
        self.publish_all();
    }

    /// "Desligar a proteção" and "Ligar a proteção". If the game is open, it glides to its new
    /// volume; from its next opening on, Stapes does not touch an ignored game at all.
    pub(super) fn set_ignored(&mut self, game: &GameId, ignored: bool) {
        tracing::info!(%game, ignored, "the player chose whether this game may be turned down");
        self.records.set_ignored(game, ignored);
        let now = self.now();
        self.change_tracked(Some(game), |open| {
            if ignored {
                open.session.ignore(now);
                return None;
            }
            // What is not a game stays on its way out.
            (!open.is_leaving()).then(|| open.session.protect(now))?
        });
        if !ignored {
            // Takes over the sessions it opened while it was ignored.
            self.outputs.rescan();
        }
        self.refresh_listening();
        self.publish_all();
    }

    /// "Não é um jogo" and "É um jogo". An open program glides back to its own volume and is let
    /// go; from its next opening on, Stapes does not touch it or remember it was opened.
    pub(super) fn set_is_game(&mut self, game: &GameId, is_game: bool) {
        tracing::info!(%game, is_game, "the player said whether this is a game");
        self.records.set_is_game(game, is_game);
        let is_ignored = self.records.knowledge.lock().is_ignored(game);
        let now = self.now();
        self.change_tracked(Some(game), |open| {
            if is_game {
                return open.stay(is_ignored, now);
            }
            open.leave(now);
            None
        });
        if is_game {
            // Takes over the sessions it has open.
            self.outputs.rescan();
        }
        self.refresh_listening();
        self.publish_all();
    }

    /// "Medir de novo": forgets how loud the game is, so it is measured the next time it opens.
    pub(super) fn remeasure(&mut self, game: &GameId) {
        tracing::info!(%game, "measurement forgotten");
        self.records.forget_reading(game);
        self.publish_all();
    }

    /// "Seu volume": the loudest any game may play.
    pub(super) fn set_reference(&mut self, loudness: Lufs) {
        let policy = self.records.set_reference(Reference::new(loudness));
        tracing::info!(reference = %policy.reference().get(), "the player picked their volume");
        self.apply_policy(policy);
    }

    /// "Proteção na primeira vez": what a game gets while it is measured.
    pub(super) fn set_blind_shield(&mut self, shield: Decibels) {
        let policy = self.records.set_blind_shield(shield);
        tracing::info!(shield = %policy.blind_shield(), "the player picked the first protection");
        self.apply_policy(policy);
    }

    /// Plays the open games by new gain rules.
    fn apply_policy(&mut self, policy: GainPolicy) {
        self.change_sessions(None, |session| session.set_policy(policy));
        self.publish_all();
    }

    pub(super) fn turn(&mut self, switch: Switch, on: bool) {
        tracing::info!(?switch, on, "the player changed a preference");
        report("a preference", switch.turn(&self.records.store, on));
        if matches!(switch, Switch::StartWithWindows) && !self.is_development {
            let unblocked = if on { autostart::unblock() } else { Ok(()) };
            if let Err(error) = unblocked.and_then(|()| autostart::set(on)) {
                tracing::warn!(%error, "could not change the Windows startup entry");
            }
        }
        self.publish();
    }
}
