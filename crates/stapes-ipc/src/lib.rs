//! The contract between the engine and the interface.
//!
//! The two processes talk over two local one-way named pipes, one JSON message per line.
//! These types are the wire format only: they are plain data, versioned by
//! [`PROTOCOL_VERSION`], and deliberately separate from the domain types in
//! `stapes-core` so the core can evolve without breaking the interface.
//!
//! The engine says [`Hello`](ToUi::Hello) as soon as an interface connects. From then on, each
//! window says [its own](ToEngine::Hello) once it is listening, and gets the engine's again and
//! the full state. The two programs are installed together, so they speak different versions
//! only halfway through an update: then the engine's hello comes alone, and the window says so.

use serde::{Deserialize, Serialize};

/// Bumped whenever a message changes in a way an older peer cannot read.
pub const PROTOCOL_VERSION: u16 = 8;

/// The pipe the engine writes to and the interface reads: one [`ToUi`] message per line.
///
/// Each Windows session (each person signed in) has an engine of its own, so the pipes are
/// named after the session.
///
/// Two one-way pipes instead of one duplex pipe: Windows serializes synchronous
/// reads and writes on the same handle, so a waiting read would block every write.
#[must_use]
pub fn events_pipe(session: u32) -> String {
    format!(r"\\.\pipe\stapes-{session}-events")
}

/// The pipe the interface writes to and the engine reads: one [`ToEngine`] message per line.
#[must_use]
pub fn commands_pipe(session: u32) -> String {
    format!(r"\\.\pipe\stapes-{session}-commands")
}

/// A game's stable key on the wire: `steam:<appid>` or `exe:<name>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameKey(pub String);

/// Messages from the engine to the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToUi {
    /// The first message of every connection, and of the answer to a window's hello.
    Hello {
        /// The engine's protocol version.
        protocol: u16,
        /// The engine's version, shown in Settings.
        engine_version: String,
    },
    /// Everything the interface needs to draw, sent after `Hello` and whenever it changes.
    Snapshot(Snapshot),
    /// Live meter values for the session in focus, about 15 per second while the panel is open.
    Meter(MeterFrame),
    /// The player clicked the tray icon: show the panel (the interface may be hidden but alive).
    ShowPanel,
    /// A game just opened audio and Stapes set its volume: show the launch notice.
    GameOpened(SessionView),
    /// "Abrir o Stapes" in the tray menu: show the main window.
    ShowMain,
    /// Every game Stapes knows, for the main window's library. Sent while the
    /// interface watches the library, whenever it changes.
    Library(Library),
    /// "Sair" in the tray menu: Stapes is closing, and the interface closes with it.
    Goodbye,
}

/// Messages from the interface to the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ToEngine {
    /// A window is listening and wants the full state.
    Hello {
        /// The interface's protocol version.
        protocol: u16,
    },
    /// Start or stop live meter frames (sent while the panel is visible).
    WatchMeters {
        /// Whether frames should flow.
        enabled: bool,
    },
    /// Start or stop library updates (sent while the main window is open).
    WatchLibrary {
        /// Whether updates should flow.
        enabled: bool,
    },
    /// Change the loudest any game may play ("Seu volume").
    SetReference {
        /// New reference, in LUFS.
        lufs: f32,
    },
    /// Change the gain a game gets while Stapes measures it for the first time.
    SetBlindShield {
        /// The shield, in dB (negative).
        db: f32,
    },
    /// Turn the launch notice on or off.
    SetLaunchNotice {
        /// Whether the notice shows when a game opens.
        enabled: bool,
    },
    /// Start Stapes with Windows, or not.
    SetStartWithWindows {
        /// Whether Stapes starts at sign-in.
        enabled: bool,
    },
    /// Change one game's fine tuning.
    SetAdjustment {
        /// The game to tune.
        game: GameKey,
        /// Fine tuning, in dB.
        db: f32,
    },
    /// Measure a game again on its next session.
    Remeasure {
        /// The game to measure.
        game: GameKey,
    },
    /// "Desligar a proteção": leave it at its own volume, now and whenever it opens.
    Ignore {
        /// The game to ignore.
        game: GameKey,
    },
    /// "Ligar a proteção": manage this game's volume again, starting now if it is open.
    Protect {
        /// The game to protect.
        game: GameKey,
    },
    /// "Não é um jogo": take a program out of the library and never touch its sound again.
    NotAGame {
        /// The program.
        game: GameKey,
    },
    /// "É um jogo": bring it back to the library, and manage its volume again.
    IsAGame {
        /// The game.
        game: GameKey,
    },
}

/// The player's preferences, as Settings shows them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Whether the player picked the reference, instead of still using the default.
    pub reference_chosen: bool,
    /// The gain a game gets while Stapes measures it for the first time, in dB.
    pub blind_shield_db: f32,
    /// Whether the launch notice shows when a game opens.
    pub launch_notice: bool,
    /// Whether Stapes starts with Windows.
    pub start_with_windows: bool,
}

/// The engine's full state as the interface sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The reference loudness, in LUFS.
    pub reference_lufs: f32,
    /// The games open right now, one session each: the ones Stapes protects first, and then the
    /// last one to open.
    pub sessions: Vec<SessionView>,
    /// Games seen recently that are not open now, most recent first.
    pub recent: Vec<RecentGame>,
    /// How many installed Steam games the engine recognizes. Zero means Steam was
    /// not found, so the panel explains why no game is being protected.
    pub steam_games: u32,
    /// The player's preferences.
    pub settings: Settings,
}

/// A game seen recently, for the "Recentes" list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentGame {
    /// The game.
    pub game: GameKey,
    /// The game's display name.
    pub title: String,
    /// How loud the game is, in LUFS, once measured.
    pub loudness_lufs: Option<f32>,
    /// The gain Stapes plays the game at, in dB, once its loudness is known.
    pub gain_db: Option<f32>,
    /// When it was last seen, in Unix milliseconds.
    pub last_seen_ms: u64,
    /// The game's images.
    pub art: GameArt,
}

/// Local images of a game's Steam library art, for those Steam has cached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameArt {
    /// The portrait cover.
    pub cover: Option<String>,
    /// The wide image with the game's logo.
    pub banner: Option<String>,
    /// The full-screen image, without the logo.
    pub hero: Option<String>,
}

impl GameArt {
    /// The path of every image the game has.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        [&self.cover, &self.banner, &self.hero]
            .into_iter()
            .flatten()
            .map(String::as_str)
    }
}

/// Every game Stapes knows: the installed Steam games and any other game it managed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    /// The installed games, the biggest first, and then the others. The list sorts and filters
    /// them its own way; the presentation picks the first ones, which the player surely knows.
    pub games: Vec<LibraryGame>,
}

/// One game in the library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGame {
    /// The game.
    pub game: GameKey,
    /// The game's display name.
    pub title: String,
    /// Whether it is a game. One the player said is not stays here only to be brought back.
    pub is_game: bool,
    /// The player told Stapes never to turn this game down.
    pub ignored: bool,
    /// How loud the game is, in LUFS, once measured.
    pub loudness_lufs: Option<f32>,
    /// The gain Stapes plays the game at, in dB, once its loudness is known.
    pub gain_db: Option<f32>,
    /// The player's fine tuning, already included in `gain_db`.
    pub adjustment_db: f32,
    /// When Stapes last saw the game play, in Unix milliseconds. `None`: never opened.
    pub last_seen_ms: Option<u64>,
    /// The game's images.
    pub art: GameArt,
}

/// An open game, ready to display.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    /// The session id.
    pub id: u64,
    /// The owning game.
    pub game: GameKey,
    /// The game's display name.
    pub title: String,
    /// What Stapes is doing with this session.
    pub state: SessionState,
    /// The gain applied in the mixer, in dB.
    pub gain_db: f32,
    /// The player's fine tuning, already included in `gain_db`.
    pub adjustment_db: f32,
    /// How loud the game is, in LUFS, once measured.
    pub loudness_lufs: Option<f32>,
    /// The game's images.
    pub art: GameArt,
}

/// What Stapes is doing with a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SessionState {
    /// Holding the game at its gain, or on the way to it.
    Protecting,
    /// Measuring an unknown game behind the blind shield.
    Measuring {
        /// Audible sound heard so far. Loading screens and silence do not count.
        heard_seconds: u32,
        /// Audible sound the measurement needs.
        needed_seconds: u32,
    },
    /// Leaving the game at its own volume, because the player said never to turn it down.
    Ignored,
}

/// Meter values for one instant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterFrame {
    /// The session being metered.
    pub session: u64,
    /// The game's own loudness before Stapes, in LUFS (momentary).
    pub input_lufs: f32,
    /// The loudness after the applied gain, in LUFS.
    pub output_lufs: f32,
}

/// Why a line could not be turned into a message.
#[derive(Debug, thiserror::Error)]
#[error("invalid message: {0}")]
pub struct DecodeError(#[from] serde_json::Error);

/// Encodes a message as one line of JSON, ending in `\n`.
///
/// # Errors
///
/// Fails for what JSON has no way to write, such as a map whose keys are not text. No message
/// here has any.
pub fn encode<T: Serialize>(message: &T) -> Result<String, serde_json::Error> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

/// Decodes one line of JSON into a message.
///
/// # Errors
///
/// Fails when the line is not valid JSON or not a known message.
pub fn decode<'a, T: Deserialize<'a>>(line: &'a str) -> Result<T, DecodeError> {
    Ok(serde_json::from_str(line.trim_end())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_a_round_trip() {
        let message = ToUi::GameOpened(SessionView {
            id: 7,
            game: GameKey("steam:730".into()),
            title: "Counter-Strike 2".into(),
            state: SessionState::Measuring {
                heard_seconds: 14,
                needed_seconds: 20,
            },
            gain_db: -12.0,
            adjustment_db: 0.0,
            loudness_lufs: None,
            art: GameArt::default(),
        });
        let line = encode(&message).unwrap();
        assert!(line.ends_with('\n'));
        assert_eq!(decode::<ToUi>(&line).unwrap(), message);
    }

    #[test]
    fn wire_format_is_camel_case_and_tagged() {
        let line = encode(&ToEngine::SetAdjustment {
            game: GameKey("steam:730".into()),
            db: -1.5,
        })
        .unwrap();
        assert_eq!(
            line,
            "{\"type\":\"setAdjustment\",\"game\":\"steam:730\",\"db\":-1.5}\n"
        );
    }

    #[test]
    fn a_library_survives_a_round_trip() {
        let message = ToUi::Library(Library {
            games: vec![LibraryGame {
                game: GameKey("steam:304390".into()),
                title: "FOR HONOR".into(),
                is_game: true,
                ignored: false,
                loudness_lufs: Some(-27.0),
                gain_db: Some(0.0),
                adjustment_db: 0.0,
                last_seen_ms: None,
                art: GameArt {
                    cover: Some(
                        r"C:\Steam\appcache\librarycache\304390\library_600x900.jpg".into(),
                    ),
                    banner: None,
                    hero: None,
                },
            }],
        });
        let line = encode(&message).unwrap();
        assert!(line.contains("\"lastSeenMs\":null"));
        assert_eq!(decode::<ToUi>(&line).unwrap(), message);
    }

    #[test]
    fn every_image_a_game_has_is_listed() {
        let art = GameArt {
            cover: Some("cover.jpg".into()),
            banner: None,
            hero: Some("hero.jpg".into()),
        };
        assert_eq!(art.paths().collect::<Vec<_>>(), ["cover.jpg", "hero.jpg"]);
    }

    #[test]
    fn unknown_messages_are_rejected() {
        assert!(decode::<ToEngine>("{\"type\":\"format\",\"drive\":\"C\"}").is_err());
    }

    #[test]
    fn each_windows_session_has_pipes_of_its_own() {
        assert_eq!(events_pipe(1), r"\\.\pipe\stapes-1-events");
        assert_ne!(commands_pipe(1), commands_pipe(2));
    }
}
