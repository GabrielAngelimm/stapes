//! The player's own mixer volume for a game: the ceiling Stapes never goes above.
//!
//! Stapes' gain is relative to it. A game the player left at 50% in the Windows mixer and that
//! Stapes cuts by 6 dB plays at 25%, and one Stapes leaves at 0 dB stays at the player's 50%,
//! never at 100%.
//!
//! Windows keeps one volume, and Stapes, the player and the game itself write to it. What each
//! change means is decided by who made it (ADR 0010 and 0011).

use stapes_core::Volume;

/// What Stapes remembers of one of the volumes Windows keeps, from the last time it changed it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LastVolume {
    /// The player's own volume.
    pub(crate) ceiling: Volume,
    /// What Stapes set, if it was recorded.
    pub(crate) applied: Option<Volume>,
}

impl LastVolume {
    /// Whether Stapes left it lower than the player's own.
    pub(crate) fn is_turned_down(&self) -> bool {
        self.applied
            .is_some_and(|applied| !applied.is_same_as(self.ceiling))
    }
}

/// The player's volume for a game that just opened showing `current` in the mixer.
///
/// If that is still what Stapes left there (the engine was killed, or the PC shut down with the
/// game open), it is the remembered one.
pub(crate) fn when_opening(current: Option<Volume>, last: Option<LastVolume>) -> Volume {
    match (current, last) {
        (Some(current), Some(last)) => match last.applied {
            Some(applied) if !current.is_same_as(applied) => current,
            _ => last.ceiling,
        },
        (Some(current), None) => current,
        (None, Some(last)) => last.ceiling,
        (None, None) => Volume::FULL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUARTER: Option<Volume> = Some(Volume::new(0.25));

    fn last(ceiling: f32, applied: Option<Volume>) -> LastVolume {
        LastVolume {
            ceiling: Volume::new(ceiling),
            applied,
        }
    }

    #[test]
    fn a_game_never_seen_opens_at_the_players_volume() {
        assert_eq!(when_opening(QUARTER, None), Volume::new(0.25));
        assert_eq!(when_opening(None, None), Volume::FULL);
    }

    #[test]
    fn a_volume_stapes_left_behind_is_never_taken_for_the_players() {
        // Otherwise each crash would turn the game down again, until it was silent.
        assert_eq!(
            when_opening(QUARTER, Some(last(1.0, QUARTER))),
            Volume::FULL
        );
    }

    #[test]
    fn a_volume_the_player_chose_between_sessions_wins() {
        let chosen = Some(Volume::new(0.6));
        assert_eq!(
            when_opening(chosen, Some(last(1.0, QUARTER))),
            Volume::new(0.6)
        );
    }

    #[test]
    fn an_entry_without_what_stapes_set_trusts_the_recorded_volume() {
        assert_eq!(
            when_opening(QUARTER, Some(last(0.8, None))),
            Volume::new(0.8)
        );
        assert_eq!(when_opening(None, Some(last(0.8, None))), Volume::new(0.8));
    }
}
