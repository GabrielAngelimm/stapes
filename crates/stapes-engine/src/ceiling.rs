//! The player's own mixer volume for a game, which Stapes never goes above.
//!
//! Stapes' gain is relative to it: a game the player left at 50% in the Windows
//! mixer and that Stapes cuts by 6 dB plays at 25%, and a game Stapes leaves at
//! 0 dB stays at the player's 50%, never at 100%.

use stapes_audio_win::{AudioError, AudioSession};
use stapes_core::Decibels;

/// The mixer volume (0.0 to 1.0) the player chose for a game before Stapes touched it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ceiling(f32);

impl Ceiling {
    /// A game the player never turned down in the mixer.
    pub(crate) const FULL: Self = Self(1.0);

    /// Wraps a mixer volume, clamped to `0.0..=1.0`.
    pub(crate) fn new(amplitude: f32) -> Self {
        Self(amplitude.clamp(0.0, 1.0))
    }

    /// The mixer volume that plays `gain` under this ceiling. A positive gain is
    /// treated as 0 dB: Stapes only lowers.
    pub(crate) fn amplitude(self, gain: Decibels) -> f32 {
        gain.to_amplitude().min(1.0) * self.0
    }

    /// The ceiling as a gain, for correcting what process capture hears.
    pub(crate) fn decibels(self) -> Decibels {
        Decibels::from_amplitude(self.0)
    }

    /// Sets `audio` to play `gain` under this ceiling.
    pub(crate) fn apply(self, audio: &AudioSession, gain: Decibels) -> Result<(), AudioError> {
        audio.set_amplitude(self.amplitude(gain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_full_ceiling_plays_the_gain_as_is() {
        assert!(close(Ceiling::FULL.amplitude(Decibels::new(-6.0206)), 0.5));
    }

    #[test]
    fn the_gain_is_relative_to_the_players_volume() {
        let half = Ceiling::new(0.5);
        assert!(close(half.amplitude(Decibels::ZERO), 0.5));
        assert!(close(half.amplitude(Decibels::new(-6.0206)), 0.25));
    }

    #[test]
    fn stapes_never_raises_above_the_ceiling() {
        assert!(close(Ceiling::new(0.4).amplitude(Decibels::new(6.0)), 0.4));
    }

    #[test]
    fn the_ceiling_converts_to_a_gain() {
        assert!((Ceiling::new(0.5).decibels().get() - -6.0206).abs() < 1e-3);
        assert!(Ceiling::FULL.decibels().get().abs() < 1e-6);
    }
}
