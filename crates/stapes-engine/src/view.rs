//! Turning engine state into what the interface draws (the `stapes-ipc` wire types).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use stapes_core::{Adjustment, GameId, LoudnessProfile, Phase, ProfileSource, Session};
use stapes_ipc::{GameArt, GameKey, ProfileSourceView, RecentGame, SessionState, SessionView};
use stapes_store::SeenGame;

use crate::knowledge::Knowledge;

/// Milliseconds since the Unix epoch, for "last seen" times.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Where a game's gain comes from, as the interface describes it.
pub(crate) fn source(
    adjustment: Adjustment,
    profile: Option<LoudnessProfile>,
) -> ProfileSourceView {
    if adjustment != Adjustment::NONE {
        return ProfileSourceView::Adjusted;
    }
    match profile.map(|p| p.source) {
        Some(ProfileSource::Community { measurements }) => {
            ProfileSourceView::Community { measurements }
        }
        Some(ProfileSource::Measured) => ProfileSourceView::Measured,
        None => ProfileSourceView::Unknown,
    }
}

/// The gain Stapes plays a game at, in dB: none at all for one the player said never to turn
/// down, or that is not a game. A game it never measured has no gain yet: what it gets is the blind shield, only until
/// the measurement is done.
pub(crate) fn known_gain(game: &GameId, knowledge: &Knowledge) -> Option<f32> {
    let loudness = knowledge.profile(game)?.loudness;
    if knowledge.is_ignored(game) || !knowledge.is_game(game) {
        return Some(0.0);
    }
    let gain = knowledge
        .policy()
        .gain_for(loudness, knowledge.adjustment(game));
    Some(gain.get())
}

fn whole_seconds(duration: Duration) -> u32 {
    u32::try_from(duration.as_secs()).unwrap_or(u32::MAX)
}

/// One managed session, ready to draw. `heard` is how far its measurement got, if it is
/// being measured.
pub(crate) fn session(
    session: &Session,
    title: &str,
    adjustment: Adjustment,
    profile: Option<LoudnessProfile>,
    heard: Duration,
    art: GameArt,
) -> SessionView {
    let state = match session.phase() {
        _ if session.is_ignored() => SessionState::Ignored,
        Phase::Measuring => SessionState::Measuring {
            heard_seconds: whole_seconds(heard),
            needed_seconds: whole_seconds(session.timing().measure_for),
        },
        Phase::Ramping { .. } => SessionState::Adjusting,
        Phase::Holding => SessionState::Protecting,
    };
    SessionView {
        id: session.id().get(),
        game: GameKey(session.game().to_string()),
        title: title.to_owned(),
        state,
        gain_db: session.gain().get(),
        adjustment_db: adjustment.get().get(),
        loudness_lufs: session.loudness().map(stapes_core::Lufs::get),
        source: source(adjustment, profile),
        art,
    }
}

/// One game seen before that is not open now.
pub(crate) fn recent(seen: &SeenGame, knowledge: &Knowledge, art: GameArt) -> RecentGame {
    RecentGame {
        game: GameKey(seen.game.to_string()),
        title: seen.title.clone(),
        loudness_lufs: knowledge.profile(&seen.game).map(|p| p.loudness.get()),
        gain_db: known_gain(&seen.game, knowledge),
        last_seen_ms: seen.last_seen_ms,
        art,
    }
}

#[cfg(test)]
mod tests {
    use stapes_core::{Decibels, GainPolicy, GameId, Lufs, SessionId, SteamAppId, Timing};

    use super::*;

    fn started(loudness: Option<Lufs>) -> Session {
        Session::start(
            SessionId::new(3),
            GameId::Steam(SteamAppId::new(730)),
            loudness,
            Adjustment::NONE,
            GainPolicy::default(),
            Timing::default(),
        )
    }

    #[test]
    fn known_game_is_protecting_with_its_community_source() {
        let profile = LoudnessProfile::community(Lufs::new(-12.4), 2418);
        let view = session(
            &started(Some(profile.loudness)),
            "CS2",
            Adjustment::NONE,
            Some(profile),
            Duration::ZERO,
            GameArt::default(),
        );
        assert_eq!(view.state, SessionState::Protecting);
        assert_eq!(
            view.source,
            ProfileSourceView::Community { measurements: 2418 }
        );
        assert_eq!(view.game, GameKey("steam:730".into()));
    }

    #[test]
    fn an_unknown_game_reports_how_far_its_measurement_got() {
        let view = session(
            &started(None),
            "CS2",
            Adjustment::NONE,
            None,
            Duration::from_millis(14_300),
            GameArt::default(),
        );
        assert_eq!(
            view.state,
            SessionState::Measuring {
                heard_seconds: 14,
                needed_seconds: 20
            }
        );
        assert_eq!(view.source, ProfileSourceView::Unknown);
    }

    #[test]
    fn an_ignored_game_says_so_while_it_glides_back_to_its_volume() {
        let mut ignored = started(Some(Lufs::new(-12.4)));
        ignored.ignore(Duration::ZERO);
        let view = session(
            &ignored,
            "CS2",
            Adjustment::NONE,
            None,
            Duration::ZERO,
            GameArt::default(),
        );
        assert_eq!(view.state, SessionState::Ignored);
    }

    #[test]
    fn fine_tuning_marks_the_source_as_the_players() {
        let tuned = Adjustment::new(Decibels::new(-1.5));
        assert_eq!(source(tuned, None), ProfileSourceView::Adjusted);
    }
}
