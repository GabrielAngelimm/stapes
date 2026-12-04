//! Everything that can happen to the engine, delivered to the orchestrator thread.

use std::time::Duration;

use stapes_audio_win::{AudioSession, VolumeChange};
use stapes_core::{GameId, Lufs, Session, SessionId};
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
    /// The player's own mixer volume, which Stapes' gain is relative to.
    pub(crate) ceiling: Ceiling,
    /// Time from Windows reporting the session to the gain being applied.
    pub(crate) latency: Duration,
    /// Whether the game opened audio just now (not found already open at startup or rescan).
    pub(crate) fresh: bool,
}

/// Messages to the orchestrator.
pub(crate) enum EngineEvent {
    /// A recognized game opened an audio session.
    Opened(Box<Opened>),
    /// A game the player said never to turn down opened a session. Stapes did not touch it.
    OpenedIgnored(GameIdentity),
    /// Someone other than Stapes changed a session's volume in the mixer.
    VolumeChanged {
        /// The session.
        session: SessionId,
        /// Its new volume, and who set it.
        change: VolumeChange,
    },
    /// A running measurement heard one more second of audible sound.
    Heard {
        /// The game being measured.
        game: GameId,
        /// How much was heard so far.
        audible: Duration,
    },
    /// A measurement finished.
    Measured {
        /// The measured game.
        game: GameId,
        /// Its loudness, already corrected for the volume it played at.
        loudness: Lufs,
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
