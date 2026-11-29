//! The rules that turn a loudness reading into a gain.

use crate::units::{Decibels, Lufs};

/// The loudness every game is brought to, chosen by the player.
///
/// Always within [`Reference::MIN`]..=[`Reference::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct Reference(Lufs);

impl Reference {
    /// Quietest reference the player can pick.
    pub const MIN: Lufs = Lufs::new(-30.0);
    /// Loudest reference the player can pick.
    pub const MAX: Lufs = Lufs::new(-12.0);
    /// The default: comfortable on most headsets.
    pub const DEFAULT: Self = Self(Lufs::new(-21.0));

    /// Creates a reference, clamping it to the allowed range.
    #[must_use]
    pub fn new(loudness: Lufs) -> Self {
        Self(Lufs::new(
            loudness.get().clamp(Self::MIN.get(), Self::MAX.get()),
        ))
    }

    /// Returns the reference loudness.
    #[must_use]
    pub const fn get(self) -> Lufs {
        self.0
    }
}

impl Default for Reference {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The player's per-game fine tuning on top of the computed gain.
///
/// Always within [`Adjustment::MIN`]..=[`Adjustment::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct Adjustment(Decibels);

impl Adjustment {
    /// Largest cut the player can add.
    pub const MIN: Decibels = Decibels::new(-12.0);
    /// Largest boost the player can ask for (still capped at 0 dB overall).
    pub const MAX: Decibels = Decibels::new(6.0);
    /// Size of one step in the interface.
    pub const STEP: Decibels = Decibels::new(0.5);
    /// No fine tuning.
    pub const NONE: Self = Self(Decibels::ZERO);

    /// Creates an adjustment, clamping it to the allowed range.
    #[must_use]
    pub fn new(gain: Decibels) -> Self {
        Self(gain.clamp(Self::MIN, Self::MAX))
    }

    /// Returns the adjustment.
    #[must_use]
    pub const fn get(self) -> Decibels {
        self.0
    }
}

/// Computes gains. Holds the player's settings that apply to every game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainPolicy {
    reference: Reference,
    floor: Decibels,
    blind_shield: Decibels,
}

impl GainPolicy {
    /// The deepest cut Stapes will apply. Below this a game is effectively muted,
    /// which would look like a bug rather than protection.
    pub const DEFAULT_FLOOR: Decibels = Decibels::new(-40.0);
    /// The gain used while a game nobody has measured is being measured.
    pub const DEFAULT_BLIND_SHIELD: Decibels = Decibels::new(-12.0);

    /// Creates a policy for the given reference, with default floor and shield.
    #[must_use]
    pub const fn new(reference: Reference) -> Self {
        Self {
            reference,
            floor: Self::DEFAULT_FLOOR,
            blind_shield: Self::DEFAULT_BLIND_SHIELD,
        }
    }

    /// Returns the policy's reference.
    #[must_use]
    pub const fn reference(&self) -> Reference {
        self.reference
    }

    /// Returns a copy of this policy with another reference.
    #[must_use]
    pub const fn with_reference(self, reference: Reference) -> Self {
        Self { reference, ..self }
    }

    /// The gain that brings a game of the given loudness to the reference.
    ///
    /// The Windows mixer can only attenuate, so the result never exceeds
    /// 0 dB: a game quieter than the reference is left untouched.
    #[must_use]
    pub fn gain_for(&self, loudness: Lufs, adjustment: Adjustment) -> Decibels {
        let wanted = (self.reference.get() - loudness) + adjustment.get();
        wanted.clamp(self.floor, Decibels::ZERO)
    }

    /// The safe gain applied to a game Stapes knows nothing about.
    #[must_use]
    pub const fn blind_shield(&self) -> Decibels {
        self.blind_shield
    }
}

impl Default for GainPolicy {
    fn default() -> Self {
        Self::new(Reference::DEFAULT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Decibels, b: f32) -> bool {
        (a.get() - b).abs() < 1e-3
    }

    #[test]
    fn loud_game_is_brought_down_to_the_reference() {
        let policy = GainPolicy::default();
        assert!(close(
            policy.gain_for(Lufs::new(-12.4), Adjustment::NONE),
            -8.6
        ));
    }

    #[test]
    fn quiet_game_is_never_boosted() {
        let policy = GainPolicy::default();
        assert!(close(
            policy.gain_for(Lufs::new(-22.5), Adjustment::NONE),
            0.0
        ));
    }

    #[test]
    fn absurdly_loud_game_stops_at_the_floor() {
        let policy = GainPolicy::default();
        assert!(close(
            policy.gain_for(Lufs::new(30.0), Adjustment::NONE),
            -40.0
        ));
    }

    #[test]
    fn adjustment_is_added_but_cannot_boost_past_unity() {
        let policy = GainPolicy::default();
        let louder = Adjustment::new(Decibels::new(2.0));
        assert!(close(policy.gain_for(Lufs::new(-12.4), louder), -6.6));
        assert!(close(policy.gain_for(Lufs::new(-20.0), louder), 0.0));
    }

    #[test]
    fn reference_and_adjustment_are_clamped() {
        assert!((Reference::new(Lufs::new(-50.0)).get().get() - -30.0).abs() < 1e-3);
        assert!(close(Adjustment::new(Decibels::new(20.0)).get(), 6.0));
    }

    #[test]
    fn changing_the_reference_changes_the_gain() {
        let policy = GainPolicy::default().with_reference(Reference::new(Lufs::new(-18.0)));
        assert!(close(
            policy.gain_for(Lufs::new(-12.4), Adjustment::NONE),
            -5.6
        ));
    }
}
