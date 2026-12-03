//! The rules that turn a loudness reading into a gain.

use crate::units::{Decibels, Lufs};

/// The loudness every game is brought to, chosen by the player.
///
/// Always within [`Reference::MIN`]..=[`Reference::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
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

/// How much Stapes evens games out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Turns down only games that open well above the reference, so a game the player
    /// already tuned is left as it is. What Stapes ships with.
    #[default]
    AgainstJumpScares,
    /// Brings every game to the reference.
    LevelAll,
}

impl Mode {
    /// How far above the reference a game may play before "contra susto" turns it down.
    /// A game the player already set a little loud stays as it is; a game that blasts
    /// is brought down to this margin, never further.
    pub const JUMP_SCARE_MARGIN: Decibels = Decibels::new(4.0);

    /// How far above the reference this mode lets a game play.
    #[must_use]
    pub const fn margin(self) -> Decibels {
        match self {
            Self::AgainstJumpScares => Self::JUMP_SCARE_MARGIN,
            Self::LevelAll => Decibels::ZERO,
        }
    }
}

/// Computes gains. Holds the player's settings that apply to every game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainPolicy {
    reference: Reference,
    mode: Mode,
    floor: Decibels,
    blind_shield: Decibels,
}

impl GainPolicy {
    /// The deepest cut Stapes will apply. Below this a game is effectively muted,
    /// which would look like a bug rather than protection.
    pub const DEFAULT_FLOOR: Decibels = Decibels::new(-40.0);
    /// The gain used while a game nobody has measured is being measured.
    pub const DEFAULT_BLIND_SHIELD: Decibels = Decibels::new(-12.0);
    /// The gentlest blind shield the player can choose: less would not protect.
    pub const MIN_BLIND_SHIELD: Decibels = Decibels::new(-6.0);
    /// The strongest blind shield the player can choose: more and the game sounds broken.
    pub const MAX_BLIND_SHIELD: Decibels = Decibels::new(-24.0);

    /// Creates a policy for the given reference that brings every game to it
    /// ([`Mode::LevelAll`]), with the default floor and shield.
    #[must_use]
    pub const fn new(reference: Reference) -> Self {
        Self {
            reference,
            mode: Mode::LevelAll,
            floor: Self::DEFAULT_FLOOR,
            blind_shield: Self::DEFAULT_BLIND_SHIELD,
        }
    }

    /// Returns the policy's mode.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Returns a copy of this policy in another mode.
    #[must_use]
    pub const fn with_mode(self, mode: Mode) -> Self {
        Self { mode, ..self }
    }

    /// Returns a copy of this policy with another blind shield, kept between
    /// [`Self::MAX_BLIND_SHIELD`] and [`Self::MIN_BLIND_SHIELD`].
    #[must_use]
    pub fn with_blind_shield(self, blind_shield: Decibels) -> Self {
        Self {
            blind_shield: blind_shield.clamp(Self::MAX_BLIND_SHIELD, Self::MIN_BLIND_SHIELD),
            ..self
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

    /// The gain that brings a game of the given loudness to the reference (or, against
    /// jump scares, to the reference plus the mode's margin).
    ///
    /// The Windows mixer can only attenuate, so the result never exceeds
    /// 0 dB: a game quieter than that is left untouched.
    ///
    /// The player's fine tuning counts from what the game would play at without it. Asking
    /// for half a decibel less is always half a decibel less, even for a game Stapes does
    /// not turn down on its own.
    #[must_use]
    pub fn gain_for(&self, loudness: Lufs, adjustment: Adjustment) -> Decibels {
        let own = (self.reference.get() - loudness) + self.mode.margin();
        (own.clamp(self.floor, Decibels::ZERO) + adjustment.get()).clamp(self.floor, Decibels::ZERO)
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
    fn against_jump_scares_leaves_a_game_a_little_above_the_reference_alone() {
        let policy = GainPolicy::default().with_mode(Mode::AgainstJumpScares);
        // Rainbow Six Siege as the player tuned it: 3,5 dB above a −21 LUFS reference.
        assert!(close(
            policy.gain_for(Lufs::new(-17.5), Adjustment::NONE),
            0.0
        ));
    }

    #[test]
    fn against_jump_scares_brings_a_blasting_game_down_to_the_margin() {
        let policy = GainPolicy::default().with_mode(Mode::AgainstJumpScares);
        // −9 LUFS is 12 dB above the reference: cut to 4 dB above it.
        assert!(close(
            policy.gain_for(Lufs::new(-9.0), Adjustment::NONE),
            -8.0
        ));
    }

    #[test]
    fn the_blind_shield_stays_within_what_protects_and_sounds_right() {
        let policy = GainPolicy::default();
        assert!(close(
            policy
                .with_blind_shield(Decibels::new(-18.0))
                .blind_shield(),
            -18.0
        ));
        assert!(close(
            policy.with_blind_shield(Decibels::new(-2.0)).blind_shield(),
            -6.0
        ));
        assert!(close(
            policy
                .with_blind_shield(Decibels::new(-40.0))
                .blind_shield(),
            -24.0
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
    fn fine_tuning_lowers_a_game_that_needs_no_cut_from_the_first_step() {
        let policy = GainPolicy::default().with_mode(Mode::AgainstJumpScares);
        let quieter = Adjustment::new(Decibels::new(-0.5));
        // Resident Evil 5, within the margin, and FOR HONOR, well below the reference.
        assert!(close(policy.gain_for(Lufs::new(-20.1), quieter), -0.5));
        assert!(close(policy.gain_for(Lufs::new(-27.0), quieter), -0.5));
    }

    /// Every combination the interface allows, in half-decibel steps: the promises that must
    /// hold for any game, not only for the examples above.
    #[test]
    fn no_settings_ever_raise_a_game_or_mute_it() {
        let steps = |from: i16, to: i16| (from * 2..=to * 2).map(|half| f32::from(half) / 2.0);
        for mode in [Mode::AgainstJumpScares, Mode::LevelAll] {
            for reference in steps(-30, -12).step_by(6) {
                let policy = GainPolicy::new(Reference::new(Lufs::new(reference))).with_mode(mode);
                for loudness in steps(-60, 6) {
                    let mut previous = GainPolicy::DEFAULT_FLOOR;
                    for db in steps(-12, 6) {
                        let gain = policy
                            .gain_for(Lufs::new(loudness), Adjustment::new(Decibels::new(db)));
                        assert!(gain <= Decibels::ZERO, "raised to {gain}");
                        assert!(gain >= GainPolicy::DEFAULT_FLOOR, "muted to {gain}");
                        assert!(gain >= previous, "asking for more gave less: {gain}");
                        previous = gain;
                    }
                }
            }
        }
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
