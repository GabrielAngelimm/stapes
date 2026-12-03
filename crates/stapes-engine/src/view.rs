//! Turning engine state into what the interface draws (the `stapes-ipc` wire types).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use stapes_core::{Adjustment, LoudnessProfile, Phase, ProfileSource, Session};
use stapes_ipc::{GameKey, ProfileSourceView, RecentGame, SessionState, SessionView};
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
) -> SessionView {
    let state = match session.phase() {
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
    }
}

/// One game seen before that is not open now, with the gain it opens with next time.
pub(crate) fn recent(seen: &SeenGame, knowledge: &Knowledge) -> RecentGame {
    let adjustment = knowledge.adjustment(&seen.game);
    let profile = knowledge.profile(&seen.game);
    let policy = knowledge.policy();
    let gain = profile.map_or(policy.blind_shield(), |profile| {
        policy.gain_for(profile.loudness, adjustment)
    });
    RecentGame {
        game: GameKey(seen.game.to_string()),
        title: seen.title.clone(),
        gain_db: gain.get(),
        source: source(adjustment, profile),
        last_seen_ms: seen.last_seen_ms,
    }
}

#[cfg(test)]
mod tests {
    use stapes_core::{Decibels, GainPolicy, GameId, Lufs, SessionId, SteamAppId, Timing};

    use super::*;

    fn started(profile: Option<LoudnessProfile>) -> Session {
        Session::start(
            SessionId::new(3),
            GameId::Steam(SteamAppId::new(730)),
            profile,
            Adjustment::NONE,
            GainPolicy::default(),
            Timing::default(),
        )
        .0
    }

    #[test]
    fn known_game_is_protecting_with_its_community_source() {
        let profile = LoudnessProfile::community(Lufs::new(-12.4), 2418);
        let view = session(
            &started(Some(profile)),
            "CS2",
            Adjustment::NONE,
            Some(profile),
            Duration::ZERO,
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
    fn fine_tuning_marks_the_source_as_the_players() {
        let tuned = Adjustment::new(Decibels::new(-1.5));
        assert_eq!(source(tuned, None), ProfileSourceView::Adjusted);
    }
}
