//! Turning engine state into what the interface draws (the `stapes-ipc` wire types). Whoever
//! sends them adds each game's images.

use std::time::Duration;

use stapes_core::{Adjustment, Decibels, Phase, Session};
use stapes_ipc::{GameArt, GameKey, RecentGame, SessionState, SessionView};
use stapes_store::SeenGame;

use crate::knowledge::Knowledge;

/// An open game. `heard` is how far its measurement got, if it is being measured.
pub(crate) fn session(
    session: &Session,
    title: &str,
    adjustment: Adjustment,
    heard: Duration,
) -> SessionView {
    let state = match session.phase() {
        _ if session.is_ignored() => SessionState::Ignored,
        Phase::Measuring => SessionState::Measuring {
            heard_seconds: whole_seconds(heard),
            needed_seconds: whole_seconds(session.timing().measure_for),
        },
        Phase::Ramping { .. } | Phase::Holding => SessionState::Protecting,
    };
    SessionView {
        id: session.id().get(),
        game: GameKey(session.game().to_string()),
        title: title.to_owned(),
        state,
        gain_db: session.gain().get(),
        adjustment_db: adjustment.get().get(),
        loudness_lufs: session.reading().map(|reading| reading.loudness.get()),
        art: GameArt::default(),
    }
}

/// One game seen before that is not open now.
pub(crate) fn recent(seen: &SeenGame, knowledge: &Knowledge) -> RecentGame {
    let reading = knowledge.reading(&seen.game);
    RecentGame {
        game: GameKey(seen.game.to_string()),
        title: seen.title.clone(),
        loudness_lufs: reading.map(|reading| reading.loudness.get()),
        gain_db: knowledge.gain(&seen.game).map(Decibels::get),
        last_seen_ms: seen.last_seen_ms,
        art: GameArt::default(),
    }
}

fn whole_seconds(duration: Duration) -> u32 {
    u32::try_from(duration.as_secs()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use stapes_core::{GainPolicy, GameId, Lufs, Reading, SessionId, SteamAppId, Timing};

    use super::*;

    fn started(loudness: Option<f32>) -> Session {
        Session::start(
            SessionId::new(3),
            GameId::Steam(SteamAppId::new(730)),
            loudness.map(|loudness| Reading {
                loudness: Lufs::new(loudness),
                is_final: true,
            }),
            Adjustment::NONE,
            GainPolicy::default(),
            Timing::default(),
        )
    }

    fn drawn(open: &Session, heard: Duration) -> SessionView {
        session(open, "CS2", Adjustment::NONE, heard)
    }

    #[test]
    fn a_known_game_is_protected() {
        let view = drawn(&started(Some(-12.4)), Duration::ZERO);
        assert_eq!(view.state, SessionState::Protecting);
        assert_eq!(view.loudness_lufs, Some(-12.4));
        assert_eq!(view.game, GameKey("steam:730".into()));
    }

    #[test]
    fn an_unknown_game_reports_how_far_its_measurement_got() {
        let view = drawn(&started(None), Duration::from_millis(14_300));
        assert_eq!(
            view.state,
            SessionState::Measuring {
                heard_seconds: 14,
                needed_seconds: 20
            }
        );
    }

    #[test]
    fn an_ignored_game_says_so_while_it_glides_back_to_its_volume() {
        let mut ignored = started(Some(-12.4));
        ignored.ignore(Duration::ZERO);
        let view = drawn(&ignored, Duration::ZERO);
        assert_eq!(view.state, SessionState::Ignored);
    }
}
