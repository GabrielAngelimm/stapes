//! The player's own mixer volume for a game, which Stapes never goes above.
//!
//! Stapes' gain is relative to it: a game the player left at 50% in the Windows
//! mixer and that Stapes cuts by 6 dB plays at 25%, and a game Stapes leaves at
//! 0 dB stays at the player's 50%, never at 100%.
//!
//! Windows has one volume per game, and both Stapes and the player write to it.
//! The rule that tells them apart (ADR 0010): a volume Stapes did not set is the
//! player's choice.

use stapes_audio_win::{AudioError, AudioSession};
use stapes_core::Decibels;

/// Mixer volumes closer than this are the same volume. Windows keeps exactly the value that
/// was set, so this only absorbs rounding.
const SAME_VOLUME: f32 = 1e-3;

/// The mixer volume (0.0 to 1.0) the player chose for a game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ceiling(f32);

/// What Stapes remembers of a game's mixer volume from the last time it changed it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LastVolume {
    /// The player's own volume.
    pub(crate) ceiling: Ceiling,
    /// The volume Stapes set, if it was recorded.
    pub(crate) applied: Option<f32>,
}

impl Ceiling {
    /// A game the player never turned down in the mixer.
    pub(crate) const FULL: Self = Self(1.0);

    /// Wraps a mixer volume, clamped to `0.0..=1.0`.
    pub(crate) fn new(amplitude: f32) -> Self {
        Self(amplitude.clamp(0.0, 1.0))
    }

    /// The player's volume for a game that just opened showing `current` in the mixer.
    ///
    /// If that is still what Stapes left there (the engine was killed, or the PC shut down
    /// with the game open), the player's volume is the remembered one.
    pub(crate) fn when_opening(current: Option<f32>, last: Option<LastVolume>) -> Self {
        match (current, last) {
            (Some(current), Some(last)) => match last.applied {
                Some(applied) if !same_volume(current, applied) => Self::new(current),
                _ => last.ceiling,
            },
            (Some(current), None) => Self::new(current),
            (None, Some(last)) => last.ceiling,
            (None, None) => Self::FULL,
        }
    }

    /// The player's volume after they moved the game's slider to `shown` while Stapes was
    /// playing it at `gain`.
    pub(crate) fn from_slider(shown: f32, gain: Decibels) -> Self {
        Self::new(shown / gain.to_amplitude().min(1.0))
    }

    /// The raw mixer volume, from 0.0 to 1.0.
    pub(crate) const fn get(self) -> f32 {
        self.0
    }

    /// The mixer volume that plays `gain` under this ceiling. A positive gain is
    /// treated as 0 dB: Stapes only lowers.
    pub(crate) fn amplitude(self, gain: Decibels) -> f32 {
        gain.to_amplitude().min(1.0) * self.0
    }

    /// Sets `audio` to play `gain` under this ceiling.
    pub(crate) fn apply(self, audio: &AudioSession, gain: Decibels) -> Result<(), AudioError> {
        audio.set_amplitude(self.amplitude(gain))
    }
}

/// Whether two mixer volumes are the same one, give or take rounding.
pub(crate) fn same_volume(a: f32, b: f32) -> bool {
    (a - b).abs() < SAME_VOLUME
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Decibels = Decibels::new(-6.0206);

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn left_at(original: f32, applied: f32) -> LastVolume {
        LastVolume {
            ceiling: Ceiling::new(original),
            applied: Some(applied),
        }
    }

    #[test]
    fn a_full_ceiling_plays_the_gain_as_is() {
        assert!(close(Ceiling::FULL.amplitude(HALF), 0.5));
    }

    #[test]
    fn the_gain_is_relative_to_the_players_volume() {
        let half = Ceiling::new(0.5);
        assert!(close(half.amplitude(Decibels::ZERO), 0.5));
        assert!(close(half.amplitude(HALF), 0.25));
    }

    #[test]
    fn stapes_never_raises_above_the_ceiling() {
        assert!(close(Ceiling::new(0.4).amplitude(Decibels::new(6.0)), 0.4));
    }

    #[test]
    fn a_game_never_seen_opens_at_the_players_volume() {
        assert_eq!(Ceiling::when_opening(Some(0.7), None), Ceiling::new(0.7));
        assert_eq!(Ceiling::when_opening(None, None), Ceiling::FULL);
    }

    #[test]
    fn a_volume_stapes_left_behind_is_never_taken_for_the_players() {
        // Otherwise each crash would turn the game down again, until it was silent.
        let last = Some(left_at(1.0, 0.25));
        assert_eq!(Ceiling::when_opening(Some(0.25), last), Ceiling::FULL);
    }

    #[test]
    fn a_volume_the_player_chose_between_sessions_wins() {
        let last = Some(left_at(1.0, 0.25));
        assert_eq!(Ceiling::when_opening(Some(0.6), last), Ceiling::new(0.6));
    }

    #[test]
    fn an_entry_without_what_stapes_set_trusts_the_recorded_volume() {
        let last = Some(LastVolume {
            ceiling: Ceiling::new(0.8),
            applied: None,
        });
        assert_eq!(Ceiling::when_opening(Some(0.2), last), Ceiling::new(0.8));
        assert_eq!(Ceiling::when_opening(None, last), Ceiling::new(0.8));
    }

    #[test]
    fn moving_the_slider_while_playing_moves_the_ceiling() {
        // Stapes plays the game at 50% of a full ceiling; the player drags it down to 20%.
        let moved = Ceiling::from_slider(0.2, HALF);
        assert!(close(moved.get(), 0.4));
        assert!(close(moved.amplitude(HALF), 0.2));
        // Dragging it all the way up asks for more than Stapes' gain allows: a full ceiling.
        assert_eq!(Ceiling::from_slider(1.0, HALF), Ceiling::FULL);
    }
}
