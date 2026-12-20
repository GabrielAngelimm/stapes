//! What the engine remembers, in the two places it has to be: the database, for the next time
//! it runs, and the memory the fast path reads.

use std::time::{SystemTime, UNIX_EPOCH};

use stapes_core::{Adjustment, Decibels, GainPolicy, GameId, Reading, Reference, Volume};
use stapes_store::{SeenGame, Store, StoreError};

use crate::knowledge::{GameIdentity, Knowledge, SharedKnowledge};
use crate::settings;

/// Keeps the two in step. What cannot be saved still counts until the engine stops.
pub(crate) struct Records {
    /// What the next run starts from.
    pub(crate) store: Store,
    /// What the fast path reads.
    pub(crate) knowledge: SharedKnowledge,
}

impl Records {
    fn change(
        &self,
        what: &'static str,
        save: impl FnOnce(&Store) -> Result<(), StoreError>,
        update: impl FnOnce(&mut Knowledge),
    ) {
        report(what, save(&self.store));
        update(&mut self.knowledge.lock());
    }

    /// Records one of the volumes Windows keeps: the player's own, and what Stapes set under it.
    pub(crate) fn set_volume(&self, volume: &str, ceiling: Volume, applied: Volume) {
        self.change(
            "a volume",
            |store| store.record_volume(volume, ceiling, applied),
            |knowledge| knowledge.remember_volume(volume, ceiling, applied),
        );
    }

    /// Records how loud a game is.
    pub(crate) fn set_reading(&self, game: &GameId, reading: Reading) {
        self.change(
            "a reading",
            |store| store.save_reading(game, reading),
            |knowledge| knowledge.set_reading(game, reading),
        );
    }

    /// Forgets how loud a game is.
    pub(crate) fn forget_reading(&self, game: &GameId) {
        self.change(
            "a forgotten reading",
            |store| store.forget_reading(game),
            |knowledge| knowledge.forget_reading(game),
        );
    }

    /// Records the player's fine tuning for a game.
    pub(crate) fn set_adjustment(&self, game: &GameId, adjustment: Adjustment) {
        self.change(
            "a fine tuning",
            |store| store.set_adjustment(game, adjustment),
            |knowledge| knowledge.set_adjustment(game, adjustment),
        );
    }

    /// Records whether a game is never to be turned down.
    pub(crate) fn set_ignored(&self, game: &GameId, ignored: bool) {
        self.change(
            "an ignored game",
            |store| store.set_ignored(game, ignored),
            |knowledge| knowledge.set_ignored(game, ignored),
        );
    }

    /// Records whether something in the player's library is a game.
    pub(crate) fn set_is_game(&self, game: &GameId, is_game: bool) {
        self.change(
            "what is a game",
            |store| store.set_is_game(game, is_game),
            |knowledge| knowledge.set_is_game(game, is_game),
        );
    }

    /// Records the loudest any game may play. Returns the gain rules from now on.
    pub(crate) fn set_reference(&self, reference: Reference) -> GainPolicy {
        let policy = self.knowledge.lock().policy().with_reference(reference);
        self.change(
            "the player's volume",
            |store| store.set_reference(reference),
            |knowledge| knowledge.set_policy(policy),
        );
        policy
    }

    /// Records what a game gets until it is measured. Returns the gain rules from now on.
    pub(crate) fn set_blind_shield(&self, shield: Decibels) -> GainPolicy {
        let policy = self.knowledge.lock().policy().with_blind_shield(shield);
        self.change(
            "the first protection",
            |store| settings::save_blind_shield(store, policy.blind_shield()),
            |knowledge| knowledge.set_policy(policy),
        );
        policy
    }

    /// Records that a game is playing.
    pub(crate) fn seen(&self, identity: &GameIdentity) {
        let GameIdentity { game, title, .. } = identity;
        report("a game seen", self.store.record_seen(game, title, now_ms()));
    }

    /// Every game ever seen, the most recent first.
    pub(crate) fn recent(&self) -> Vec<SeenGame> {
        self.store.recent().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read the games seen");
            Vec::new()
        })
    }
}

/// Logs what could not be saved.
pub(crate) fn report(what: &'static str, saved: Result<(), StoreError>) {
    if let Err(error) = saved {
        tracing::error!(what, %error, "could not save");
    }
}

/// Milliseconds since the Unix epoch.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| u64::try_from(now.as_millis()).unwrap_or(u64::MAX))
}
