//! Games opening, being measured, changing and closing.

use std::time::Duration;

use stapes_audio_win::{ChangedBy, VolumeChange};
use stapes_core::{Decibels, GameId, Phase, Reading, Session, SessionId};
use stapes_steam::Catalog;

use super::Orchestrator;
use crate::events::{LeftAlone, Opened};
use crate::records::Records;
use crate::tracked::Tracked;

/// A first gain that took longer than this may have come after the game's first sound.
const LATE: Duration = Duration::from_millis(5);

impl Orchestrator {
    pub(super) fn on_opened(&mut self, opened: Opened) {
        let game = &opened.identity.title;
        let latency_ms = opened.latency.as_secs_f64() * 1000.0;
        tracing::info!(
            %game,
            gain = %opened.session.gain(),
            latency_ms,
            known = opened.session.reading().is_some(),
            "game opened audio",
        );
        let fresh = opened.fresh;
        if fresh && opened.latency > LATE {
            tracing::warn!(%game, latency_ms, "the first gain took long");
        }
        // Its voice chat may open later, and it is still the same game.
        let game_just_opened = fresh && self.sessions_of(opened.session.game()).next().is_none();
        let identity = opened.identity.clone();
        // Before anything that can wait: the game may move its slider right now.
        let id = self.track(opened);
        self.records.seen(&identity);
        self.refresh_listening();
        self.publish_all();
        if game_just_opened {
            self.show_notice(id);
        }
    }

    /// Starts managing a session.
    pub(super) fn track(&mut self, opened: Opened) -> SessionId {
        // A game that opens another session, like its voice chat, is as loud as it was already
        // heard to be. What its launcher played says nothing about it.
        let heard = self
            .sessions_of(opened.session.game())
            .filter(|open| opened.identity.is_helper || !open.identity.is_helper)
            .find_map(|open| open.session.reading());
        let mut open = Tracked::new(opened, self.events.clone());
        if open.session.reading().is_none()
            && let Some(reading) = heard
        {
            // From the shield it glides, so there is no gain to set now.
            let _ = open.session.on_measured(reading, self.now());
        }
        self.catch_up_with_the_player(&mut open);
        record_volume(&self.records, &open);
        let id = open.session.id();
        self.open.insert(id, open);
        id
    }

    /// Takes in what the player chose after the fast path decided about a session: only the ones
    /// that were being managed by then followed it.
    fn catch_up_with_the_player(&mut self, open: &mut Tracked) {
        let now = self.now();
        let game = open.session.game().clone();
        let (policy, adjustment, is_ignored, is_game) = {
            let knowledge = self.records.knowledge.lock();
            (
                knowledge.policy(),
                knowledge.adjustment(&game),
                knowledge.is_ignored(&game),
                knowledge.is_game(&game),
            )
        };
        let session = &mut open.session;
        let gains = [
            session.set_policy(policy),
            session.set_adjustment(adjustment),
        ];
        for gain in gains.into_iter().flatten() {
            set_gain(&self.records, open, gain);
        }
        if is_ignored {
            open.session.ignore(now);
        }
        if !is_game {
            open.leave(now);
        }
    }

    /// Something the player wants left alone opened. The library still shows when a game was
    /// last played.
    pub(super) fn on_left_alone(&mut self, left: &LeftAlone) {
        let LeftAlone {
            identity,
            volume,
            given_back,
        } = left;
        if let Some(own) = *given_back {
            tracing::info!(game = %identity.title, volume = %own, "left alone; its own volume is back");
            self.records.set_volume(volume, own, own);
        }
        let is_game = self.records.knowledge.lock().is_game(&identity.game);
        if is_game {
            self.records.seen(identity);
            self.publish_library();
        }
    }

    /// Reads the Steam library again: a game may have come or gone.
    pub(super) fn read_library(&mut self) {
        let known = self.records.knowledge.lock().catalog().clone();
        self.catalog_reader.read(known);
    }

    pub(super) fn on_catalog_read(&mut self, catalog: Option<Catalog>) {
        let changed =
            catalog.is_some_and(|catalog| self.records.knowledge.lock().set_catalog(catalog));
        if self.catalog_reader.delivered() {
            // Asked for meanwhile. It starts from what was just read.
            self.read_library();
        }
        if changed {
            self.artwork.forget();
            // A game that only now can be recognized may be open.
            self.outputs.rescan();
            self.publish_all();
        }
    }

    /// Someone other than Stapes changed a session's volume: the player or the game itself.
    pub(super) fn on_volume_changed(&mut self, id: SessionId, change: VolumeChange) {
        if let Some(open) = self.open.get_mut(&id) {
            open.on_volume_changed(change);
        }
    }

    /// The slider of a session that just opened moved, and Windows may not have said so yet.
    pub(super) fn on_slider_moved(&mut self, id: SessionId) {
        if let Some(open) = self.open.get_mut(&id) {
            open.read_slider();
        }
    }

    /// Records the volumes someone else changed since the last check. Once per check is enough:
    /// a slider being dragged changes dozens of times a second.
    pub(super) fn settle(&mut self) {
        for open in self.open.values_mut() {
            let Some(by) = open.settle() else {
                continue;
            };
            if by == ChangedBy::Mixer {
                let volume = open.slider().shown();
                tracing::info!(game = %open.identity.title, %volume, "the player moved the game's slider in the mixer");
            }
            record_volume(&self.records, open);
        }
    }

    /// A measurement heard a little more of the game: the windows show its progress.
    pub(super) fn on_heard(&mut self, session: SessionId, audible: Duration) {
        let Some((game, listening)) = self.measured_through(session) else {
            return;
        };
        listening.heard = audible;
        let game = game.clone();
        let is_waiting = |open: &Tracked| open.session.phase() == Phase::Measuring;
        if self.sessions_of(&game).any(is_waiting) {
            self.publish();
        }
    }

    /// A game was measured: its sessions go to their volume. If that was the last word, it
    /// opens there from now on.
    pub(super) fn on_measured(&mut self, session: SessionId, mut reading: Reading) {
        let Some((game, listening)) = self.measured_through(session) else {
            return;
        };
        if reading.is_final {
            drop(listening.listener.take());
        }
        // What a launcher plays says nothing about the game it comes with.
        reading.is_final &= !listening.is_helper;
        let game = game.clone();
        tracing::info!(%game, loudness = %reading.loudness, is_final = reading.is_final, "measured");
        if reading.is_final {
            self.records.set_reading(&game, reading.loudness);
        }
        let now = self.now();
        self.change_sessions(Some(&game), |session| session.on_measured(reading, now));
        self.refresh_listening();
        self.publish_all();
    }

    pub(super) fn sessions_of(&self, game: &GameId) -> impl Iterator<Item = &Tracked> {
        self.open
            .values()
            .filter(move |open| open.session.game() == game)
    }

    /// Applies a change to the sessions of one game, or of every game, and sets the gains it
    /// answers with. Returns whether anything changed.
    pub(super) fn change_sessions(
        &mut self,
        game: Option<&GameId>,
        change: impl Fn(&mut Session) -> Option<Decibels>,
    ) -> bool {
        self.change_tracked(game, |open| change(&mut open.session))
    }

    /// Like [`change_sessions`](Self::change_sessions), for changes to more than the session.
    pub(super) fn change_tracked(
        &mut self,
        game: Option<&GameId>,
        change: impl Fn(&mut Tracked) -> Option<Decibels>,
    ) -> bool {
        let mut changed = false;
        for open in self.open.values_mut() {
            if game.is_some_and(|game| open.session.game() != game) {
                continue;
            }
            let phase = open.session.phase();
            let gain = change(open);
            changed |= gain.is_some() || open.session.phase() != phase;
            if let Some(gain) = gain {
                set_gain(&self.records, open, gain);
            }
        }
        changed
    }

    /// Lets go of the sessions with nothing left to manage. Returns whether there were any.
    pub(super) fn sweep(&mut self) -> bool {
        let done: Vec<_> = self.open.extract_if(|_, open| open.is_done()).collect();
        if done.is_empty() {
            return false;
        }
        let mut may_be_back = false;
        for (_, open) in done {
            let game = &open.identity.title;
            if open.is_leaving() {
                tracing::info!(%game, "not a game: let go at its own volume");
            } else {
                tracing::info!(%game, "game closed audio");
                self.records.seen(&open.identity);
                may_be_back |= open.audio().is_running();
            }
            self.let_go(&open);
        }
        if may_be_back {
            // It may have opened the same session again before this check, and then the fast
            // path took it for the one that closed.
            self.outputs.rescan();
        }
        self.refresh_listening();
        self.publish_library();
        true
    }

    /// Stops managing a session and puts the player's own volume back in the mixer (ADR 0010).
    pub(super) fn let_go(&self, open: &Tracked) {
        if let Err(error) = open.give_back() {
            tracing::warn!(game = %open.identity.title, %error, "could not give the volume back");
        }
        record_volume(&self.records, open);
        let mut knowledge = self.records.knowledge.lock();
        knowledge.close(open.audio().instance_id());
    }
}

fn set_gain(records: &Records, open: &mut Tracked, gain: Decibels) {
    tracing::debug!(game = %open.identity.title, %gain, "new gain");
    if let Err(error) = open.set_gain(gain) {
        tracing::warn!(game = %open.identity.title, %error, "could not set the gain");
        return;
    }
    record_volume(records, open);
}

/// Writes the session's volumes to the journal: in memory for the fast path, and on disk in
/// case the engine is killed.
fn record_volume(records: &Records, open: &Tracked) {
    let slider = open.slider();
    records.set_volume(open.audio().volume_id(), slider.ceiling(), slider.shown());
}
