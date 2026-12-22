//! The pages mirror these messages by hand, in TypeScript (`protocol.ts`). Here is one of each as
//! TypeScript too: the check of the interface (`npm run ui:check`) only passes if the mirror is
//! right.

use std::fs;
use std::path::Path;

use serde::Serialize;
use stapes_ipc::{
    GameArt, GameKey, Library, LibraryGame, MeterFrame, PROTOCOL_VERSION, RecentGame, SessionState,
    SessionView, Settings, Snapshot, ToEngine, ToUi, encode,
};

const SAMPLES: &str = "../../apps/ui/src/lib/protocol.samples.ts";

#[test]
fn the_pages_have_a_sample_of_every_message() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLES);
    let samples = format!(
        "// Um exemplo de cada mensagem, escrito pelo teste `pages` de `crates/stapes-ipc`. Não mude à mão.\n\
         \n\
         import type {{ ToEngine, ToUi }} from \"./protocol\";\n\
         \n\
         export const TO_UI: ToUi[] = [\n{}];\n\
         \n\
         export const TO_ENGINE: ToEngine[] = [\n{}];\n",
        lines(&to_ui()).unwrap(),
        lines(&to_engine()).unwrap(),
    );
    // Git may have written the file with the line endings of Windows.
    let known = fs::read_to_string(&path).unwrap_or_default();
    if known.replace("\r\n", "\n") != samples {
        fs::write(&path, samples).unwrap();
        panic!("the messages changed: {SAMPLES} was written again, so check the interface too");
    }
}

/// One line of an array for each message.
fn lines<T: Serialize>(messages: &[T]) -> Result<String, serde_json::Error> {
    let line = |message| Ok(format!("  {},\n", encode(message)?.trim_end()));
    messages.iter().map(line).collect()
}

/// What the engine tells the pages. The native side of the interface answers the rest.
fn to_ui() -> Vec<ToUi> {
    let measuring = SessionState::Measuring {
        heard_seconds: 14,
        needed_seconds: 20,
    };
    vec![
        ToUi::Hello {
            protocol: PROTOCOL_VERSION,
            engine_version: "1.0.0".into(),
        },
        ToUi::Snapshot(Snapshot {
            reference_lufs: -20.0,
            sessions: vec![
                session(SessionState::Protecting, Some(-17.5)),
                session(measuring, None),
                session(SessionState::Ignored, None),
            ],
            recent: vec![recent(Some(-12.0)), recent(None)],
            steam_games: 12,
            settings: Settings {
                reference_chosen: true,
                blind_shield_db: -12.0,
                launch_notice: true,
                start_with_windows: false,
            },
        }),
        ToUi::Meter(MeterFrame {
            session: 1,
            input_lufs: -17.5,
            output_lufs: -21.0,
        }),
        ToUi::ShowPanel,
        ToUi::GameOpened(session(measuring, None)),
        ToUi::Library(Library {
            games: vec![in_library(Some(-12.0)), in_library(None)],
        }),
    ]
}

/// What the pages tell the engine.
fn to_engine() -> Vec<ToEngine> {
    let game = GameKey("steam:304390".into());
    vec![
        ToEngine::Hello {
            protocol: PROTOCOL_VERSION,
        },
        ToEngine::SetReference { lufs: -20.0 },
        ToEngine::SetBlindShield { db: -12.0 },
        ToEngine::SetLaunchNotice { enabled: true },
        ToEngine::SetStartWithWindows { enabled: true },
        ToEngine::SetAdjustment {
            game: game.clone(),
            db: -1.5,
        },
        ToEngine::Remeasure { game: game.clone() },
        ToEngine::Ignore { game: game.clone() },
        ToEngine::Protect { game: game.clone() },
        ToEngine::NotAGame { game: game.clone() },
        ToEngine::IsAGame { game },
    ]
}

fn session(state: SessionState, loudness_lufs: Option<f32>) -> SessionView {
    SessionView {
        id: 1,
        game: GameKey("steam:304390".into()),
        title: "FOR HONOR".into(),
        state,
        gain_db: -3.5,
        adjustment_db: 0.0,
        loudness_lufs,
        art: art(),
    }
}

fn recent(loudness_lufs: Option<f32>) -> RecentGame {
    RecentGame {
        game: GameKey("steam:304390".into()),
        title: "FOR HONOR".into(),
        loudness_lufs,
        gain_db: loudness_lufs.map(|_| -8.0),
        last_seen_ms: 1_797_000_000_000,
        art: art(),
    }
}

fn in_library(loudness_lufs: Option<f32>) -> LibraryGame {
    LibraryGame {
        game: GameKey("steam:304390".into()),
        title: "FOR HONOR".into(),
        is_game: true,
        ignored: false,
        loudness_lufs,
        gain_db: loudness_lufs.map(|_| -8.0),
        adjustment_db: 0.0,
        last_seen_ms: loudness_lufs.map(|_| 1_797_000_000_000),
        art: art(),
    }
}

fn art() -> GameArt {
    GameArt {
        cover: Some("cover.jpg".into()),
        banner: Some("banner.jpg".into()),
        hero: None,
    }
}
