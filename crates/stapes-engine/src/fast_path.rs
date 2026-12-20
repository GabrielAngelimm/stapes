//! The time-critical path: runs on the Windows notification thread the instant
//! a session opens, and must set the volume before the game's first sound.
//!
//! It only reads memory (no database, no network), decides through the pure
//! core, applies the first gain, and hands the rest to the orchestrator.

use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::Instant;

use stapes_audio_win::{AudioSession, executable_path};
use stapes_core::Session;

use crate::events::{EngineEvent, Opened};
use crate::knowledge::Knowledge;

/// Handles a session Windows just reported (or one found open at startup).
pub(crate) fn on_session(
    knowledge: &Mutex<Knowledge>,
    events: &Sender<EngineEvent>,
    audio: AudioSession,
    created_at: Instant,
    fresh: bool,
) {
    if audio.process_id() == 0 || audio.is_system_sounds() {
        return;
    }
    let Some(executable) = executable_path(audio.process_id()) else {
        return;
    };
    let Ok(mut knowledge) = knowledge.lock() else {
        return;
    };
    let Some(identity) = knowledge.identify(&executable) else {
        return;
    };
    if !knowledge.is_game(&identity.game) {
        return;
    }
    if knowledge.is_ignored(&identity.game) {
        let _ = events.send(EngineEvent::OpenedIgnored(identity));
        return;
    }
    let ceiling = knowledge.ceiling(audio.volume_id(), &executable, audio.amplitude().ok());
    if !knowledge.claim_session(audio.instance_id(), audio.volume_id()) {
        return;
    }

    let session = Session::start(
        knowledge.next_session_id(),
        identity.game.clone(),
        knowledge.profile(&identity.game).map(|p| p.loudness),
        knowledge.adjustment(&identity.game),
        knowledge.policy(),
        knowledge.timing(),
    );
    let first = ceiling.amplitude(session.gain());
    knowledge.remember_volume(audio.volume_id(), ceiling, first);
    drop(knowledge);

    if let Err(error) = audio.set_amplitude(first) {
        tracing::warn!(%error, "could not apply the first gain");
    }
    let latency = created_at.elapsed();

    let opened = Opened {
        audio,
        session,
        identity,
        ceiling,
        latency,
        fresh,
    };
    let _ = events.send(EngineEvent::Opened(Box::new(opened)));
}
