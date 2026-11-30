//! Turning engine state into what the interface draws (the `stapes-ipc` wire types).

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use stapes_core::{Adjustment, LoudnessProfile, Phase, ProfileSource, Session};
use stapes_ipc::{GameKey, ProfileSourceView, SessionState, SessionView};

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

/// One managed session, ready to draw.
pub(crate) fn session(
    session: &Session,
    title: &str,
    adjustment: Adjustment,
    profile: Option<LoudnessProfile>,
    now: Duration,
) -> SessionView {
    let state = match session.phase() {
        Phase::Measuring { since } => SessionState::Measuring {
            elapsed_ms: u32::try_from(now.saturating_sub(since).as_millis()).unwrap_or(u32::MAX),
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
            Duration::ZERO,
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
    fn unknown_game_reports_how_long_it_has_been_measured() {
        let view = session(
            &started(None),
            "CS2",
            Adjustment::NONE,
            None,
            Duration::from_millis(14_300),
        );
        assert_eq!(view.state, SessionState::Measuring { elapsed_ms: 14_300 });
        assert_eq!(view.source, ProfileSourceView::Unknown);
    }

    #[test]
    fn fine_tuning_marks_the_source_as_the_players() {
        let tuned = Adjustment::new(Decibels::new(-1.5));
        assert_eq!(source(tuned, None), ProfileSourceView::Adjusted);
    }
}
