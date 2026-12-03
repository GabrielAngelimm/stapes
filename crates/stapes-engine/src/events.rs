//! Everything that can happen to the engine, delivered to the orchestrator thread.

use std::time::Duration;

use stapes_audio_win::AudioSession;
use stapes_core::{Effect, Lufs, Session, SessionId};
use stapes_ipc::ToEngine;
use stapes_win::tray::TrayEvent;

use crate::ceiling::Ceiling;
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
    /// The player's own mixer volume, which Stapes' gain is relative to.
    pub(crate) ceiling: Ceiling,
    /// Effects the fast path left for the orchestrator (everything but the first gain).
    pub(crate) pending: Vec<Effect>,
    /// Time from Windows reporting the session to the gain being applied.
    pub(crate) latency: Duration,
    /// Whether the game opened audio just now (not found already open at startup or rescan).
    pub(crate) fresh: bool,
}

/// Messages to the orchestrator.
pub(crate) enum EngineEvent {
    /// A recognized game opened an audio session.
    Opened(Box<Opened>),
    /// A running measurement heard one more second of audible sound.
    Heard {
        /// The session being measured.
        session: SessionId,
        /// How much was heard so far.
        audible: Duration,
    },
    /// A measurement finished: the game's loudness, or `None` if it stayed silent.
    Measured {
        /// The measured session.
        session: SessionId,
        /// The reading, already corrected for the gain applied while measuring.
        result: Result<Option<Lufs>, String>,
    },
    /// Live loudness of the session the panel shows.
    Meter {
        /// The metered session.
        session: SessionId,
        /// The game's own loudness.
        input: Lufs,
        /// What reaches the player after Stapes' gain.
        output: Lufs,
    },
    /// The interface that was sending commands closed.
    UiClosed,
    /// The interface sent a command.
    Command(ToEngine),
    /// An audio output appeared, disappeared or became the default.
    DevicesChanged,
    /// The player used the tray icon.
    Tray(TrayEvent),
    /// Stop: restore every volume and exit.
    Shutdown,
}
