//! Everything that can happen to the engine, delivered to the orchestrator thread.

use std::sync::Arc;
use std::time::Duration;

use stapes_audio_win::VolumeChange;
use stapes_core::{Lufs, Reading, Session, SessionId, Volume};
use stapes_ipc::ToEngine;
use stapes_steam::Catalog;
use stapes_win::tray::TrayEvent;

use crate::audio::GameAudio;
use crate::knowledge::GameIdentity;

/// Messages to the orchestrator.
pub(crate) enum EngineEvent {
    /// A game opened audio, and the fast path already applied its first gain.
    Opened(Box<Opened>),
    /// Something the player wants left alone opened audio.
    LeftAlone(LeftAlone),
    /// A game opened audio and the library read so far does not name it: it was just installed, or
    /// it runs from elsewhere.
    LibraryChanged,
    /// The Steam library was read, or could not be.
    CatalogRead(Option<Catalog>),
    /// Someone other than Stapes changed a session's volume in the mixer.
    VolumeChanged {
        /// The session.
        session: SessionId,
        /// Its new volume, and who set it.
        change: VolumeChange,
    },
    /// The slider of a session that just opened moved. Windows may not have said so yet.
    SliderMoved {
        /// The session.
        session: SessionId,
    },
    /// A game being measured played one more second of audible sound.
    Heard {
        /// The session it is measured through.
        session: SessionId,
        /// How much was heard so far.
        audible: Duration,
    },
    /// A measurement got to a reading.
    Measured {
        /// The session the game is measured through.
        session: SessionId,
        /// How loud it is.
        reading: Reading,
    },
    /// Live loudness of the session the panel shows.
    Meter {
        /// The metered session.
        session: SessionId,
        /// The game's own loudness.
        input: Lufs,
        /// What reaches the player, after the mixer.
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

/// A game's session, already playing at its first gain.
pub(crate) struct Opened {
    /// Which game it is.
    pub(crate) identity: GameIdentity,
    /// The session in the mixer.
    pub(crate) audio: Arc<dyn GameAudio>,
    /// The domain's session, already started.
    pub(crate) session: Session,
    /// The player's own mixer volume, which Stapes' gain is relative to.
    pub(crate) ceiling: Volume,
    /// Whether the game opened audio just now, and was not found with it already open.
    pub(crate) fresh: bool,
    /// Time from Windows reporting the session to the gain being applied.
    pub(crate) latency: Duration,
}

/// A session Stapes does not manage.
pub(crate) struct LeftAlone {
    /// What opened it.
    pub(crate) identity: GameIdentity,
    /// Names the volume Windows keeps for it.
    pub(crate) volume: String,
    /// Where its slider was put back, if the mixer still showed a volume Stapes had left.
    pub(crate) given_back: Option<Volume>,
}
