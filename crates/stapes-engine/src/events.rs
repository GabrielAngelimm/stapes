//! Everything that can happen to the engine, delivered to the orchestrator thread.

use std::time::Duration;

use stapes_audio_win::AudioSession;
use stapes_core::{Effect, Lufs, Session, SessionId};

use crate::knowledge::GameIdentity;

/// A game opened audio and the fast path already applied its first gain.
pub(crate) struct Opened {
    /// The mixer session.
    pub(crate) audio: AudioSession,
    /// The domain session, already started.
    pub(crate) session: Session,
    /// Which game it is.
    pub(crate) identity: GameIdentity,
    /// Full path of the game's executable.
    pub(crate) executable: String,
    /// The mixer volume before Stapes touched it, for the journal.
    pub(crate) original: Option<f32>,
    /// Effects the fast path left for the orchestrator (everything but the first gain).
    pub(crate) pending: Vec<Effect>,
    /// Time from Windows reporting the session to the gain being applied.
    pub(crate) latency: Duration,
}

/// Messages to the orchestrator.
pub(crate) enum EngineEvent {
    /// A recognized game opened an audio session.
    Opened(Box<Opened>),
    /// A measurement finished: the game's loudness, or `None` if it stayed silent.
    Measured {
        /// The measured session.
        session: SessionId,
        /// The reading, already corrected for the gain applied while measuring.
        result: Result<Option<Lufs>, String>,
    },
    /// Stop: restore every volume and exit.
    Shutdown,
}
