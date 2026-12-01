//! The time-critical path: runs on the Windows notification thread the instant
//! a session opens, and must set the volume before the game's first sound.
//!
//! It only reads memory (no database, no network), decides through the pure
//! core, applies the first gain, and hands the rest to the orchestrator.

use std::sync::Mutex;
use std::sync::mpsc::Sender;
use std::time::Instant;

use stapes_audio_win::{AudioSession, executable_path};
use stapes_core::{Effect, Session};

use crate::ceiling::Ceiling;
use crate::events::{EngineEvent, Opened};
use crate::knowledge::Knowledge;

/// Handles a session Windows just reported (or one found open at startup).
pub(crate) fn on_session(
    knowledge: &Mutex<Knowledge>,
    events: &Sender<EngineEvent>,
    audio: AudioSession,
    created_at: Instant,
    epoch: Instant,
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
    if knowledge.is_ignored(&identity.game) || !knowledge.claim_session(audio.instance_id()) {
        return;
    }

    let original = audio.amplitude().ok();
    let ceiling: Ceiling = knowledge.ceiling(&executable, original);
    let (session, effects) = Session::start(
        knowledge.next_session_id(),
        identity.game.clone(),
        knowledge.profile(&identity.game),
        knowledge.adjustment(&identity.game),
        knowledge.policy(),
        knowledge.timing(),
        created_at.saturating_duration_since(epoch),
    );
    drop(knowledge);

    let mut pending = Vec::new();
    for effect in effects {
        match effect {
            Effect::SetGain(gain) => {
                if let Err(error) = ceiling.apply(&audio, gain) {
                    tracing::warn!(%error, "could not apply the first gain");
                }
            }
            other => pending.push(other),
        }
    }
    let latency = created_at.elapsed();

    let opened = Opened {
        audio,
        session,
        identity,
        executable,
        original,
        ceiling,
        pending,
        latency,
        fresh,
    };
    let _ = events.send(EngineEvent::Opened(Box::new(opened)));
}
