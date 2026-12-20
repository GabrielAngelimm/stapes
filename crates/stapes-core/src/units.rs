//! Strongly typed audio units.
//!
//! A loudness reading ([`Lufs`]), a gain ([`Decibels`]) and a position of a
//! slider in the Windows mixer ([`Volume`]) are all plain numbers on the wire,
//! but mixing them up is a real bug. Newtypes make the compiler catch it: the
//! only way to get a gain from two loudness values is to subtract them.

use core::fmt;
use core::ops::{Add, Neg, Sub};

/// Smallest amplitude considered audible when converting to decibels (−120 dB).
const AMPLITUDE_FLOOR: f32 = 1e-6;

/// Mixer volumes closer than this are the same volume. Windows keeps exactly the value that
/// was set, so this only absorbs rounding.
const SAME_VOLUME: f32 = 1e-3;

/// A relative level or gain, in decibels.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Decibels(f32);

impl Decibels {
    /// Unity gain: the signal passes unchanged.
    pub const ZERO: Self = Self(0.0);

    /// Wraps a raw decibel value.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    /// Returns the raw decibel value.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// What to multiply a sample by to apply this gain.
    #[must_use]
    pub fn to_amplitude(self) -> f32 {
        10_f32.powf(self.0 / 20.0)
    }

    /// The gain that multiplying a sample by `amplitude` gives.
    ///
    /// Silence is floored at −120 dB so the result is always finite.
    #[must_use]
    pub fn from_amplitude(amplitude: f32) -> Self {
        Self(20.0 * amplitude.max(AMPLITUDE_FLOOR).log10())
    }

    /// Restricts the gain to `min..=max`.
    ///
    /// `min` must not be greater than `max`.
    #[must_use]
    pub fn clamp(self, min: Self, max: Self) -> Self {
        Self(self.0.clamp(min.0, max.0))
    }

    /// Linear interpolation between `self` and `to`, with `t` clamped to `0.0..=1.0`.
    #[must_use]
    pub fn lerp(self, to: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self(self.0 + (to.0 - self.0) * t)
    }
}

impl Add for Decibels {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Decibels {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl Neg for Decibels {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl fmt::Display for Decibels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:+.1} dB", self.0)
    }
}

/// Perceived loudness in LUFS (ITU-R BS.1770 / EBU R128).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Lufs(f32);

impl Lufs {
    /// Wraps a raw LUFS value.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self(value)
    }

    /// Returns the raw LUFS value.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl Sub for Lufs {
    type Output = Decibels;

    /// The difference between two loudness readings is a gain.
    fn sub(self, rhs: Self) -> Decibels {
        Decibels(self.0 - rhs.0)
    }
}

impl Add<Decibels> for Lufs {
    type Output = Self;

    /// Applying a gain to a loudness reading gives the resulting loudness.
    fn add(self, rhs: Decibels) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl fmt::Display for Lufs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1} LUFS", self.0)
    }
}

/// Where an app's slider is in the Windows mixer, from 0.0 (silent) to 1.0 (as loud as the
/// app plays).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Volume(f32);

impl Volume {
    /// An app nobody turned down.
    pub const FULL: Self = Self(1.0);

    /// Wraps a mixer volume, kept within `0.0..=1.0`.
    #[must_use]
    pub const fn new(value: f32) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    /// Returns the raw mixer volume.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// Whether both are the same volume, give or take rounding.
    #[must_use]
    pub fn is_same_as(self, other: Self) -> bool {
        (self.0 - other.0).abs() < SAME_VOLUME
    }

    /// This volume with `gain` applied under it. A positive gain counts as none: the mixer
    /// only attenuates.
    #[must_use]
    pub fn with_gain(self, gain: Decibels) -> Self {
        Self(self.0 * gain.to_amplitude().min(1.0))
    }

    /// The volume that shows as this one once `gain` is applied: undoes
    /// [`with_gain`](Self::with_gain), as far as the mixer goes.
    #[must_use]
    pub fn without_gain(self, gain: Decibels) -> Self {
        Self::new(self.0 / gain.to_amplitude().min(1.0))
    }

    /// The gain this volume gives to what the app plays.
    #[must_use]
    pub fn to_gain(self) -> Decibels {
        Decibels::from_amplitude(self.0)
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1}%", self.0 * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn unity_gain_is_full_amplitude() {
        assert!(close(Decibels::ZERO.to_amplitude(), 1.0));
    }

    #[test]
    fn minus_six_db_is_about_half_amplitude() {
        assert!(close(Decibels::new(-6.0206).to_amplitude(), 0.5));
    }

    #[test]
    fn amplitude_round_trips() {
        let gain = Decibels::new(-8.6);
        assert!(close(
            Decibels::from_amplitude(gain.to_amplitude()).get(),
            -8.6
        ));
    }

    #[test]
    fn silence_is_floored_instead_of_infinite() {
        assert!(close(Decibels::from_amplitude(0.0).get(), -120.0));
    }

    #[test]
    fn loudness_difference_is_a_gain() {
        let gain: Decibels = Lufs::new(-21.0) - Lufs::new(-12.4);
        assert!(close(gain.get(), -8.6));
    }

    #[test]
    fn applying_a_gain_moves_the_loudness() {
        let result = Lufs::new(-12.4) + Decibels::new(-8.6);
        assert!(close(result.get(), -21.0));
    }

    #[test]
    fn lerp_clamps_progress() {
        let from = Decibels::new(-12.0);
        let to = Decibels::new(-4.0);
        assert!(close(from.lerp(to, 0.5).get(), -8.0));
        assert!(close(from.lerp(to, 2.0).get(), -4.0));
        assert!(close(from.lerp(to, -1.0).get(), -12.0));
    }

    #[test]
    fn a_volume_stays_within_the_mixer() {
        assert_eq!(Volume::new(1.4), Volume::FULL);
        assert_eq!(Volume::new(-0.2), Volume::new(0.0));
    }

    #[test]
    fn a_gain_applies_under_the_volume_and_never_raises_it() {
        let half = Volume::new(0.5);
        let minus_six = Decibels::new(-6.0206);
        assert!(half.with_gain(minus_six).is_same_as(Volume::new(0.25)));
        assert!(half.with_gain(Decibels::ZERO).is_same_as(half));
        assert!(half.with_gain(Decibels::new(6.0)).is_same_as(half));
    }

    #[test]
    fn a_gain_can_be_taken_back_out_of_a_volume() {
        let minus_six = Decibels::new(-6.0206);
        let shown = Volume::new(0.2);
        assert!(shown.without_gain(minus_six).is_same_as(Volume::new(0.4)));
        // More than the gain allows: the mixer ends at its full volume.
        assert_eq!(Volume::FULL.without_gain(minus_six), Volume::FULL);
    }

    #[test]
    fn display_uses_explicit_sign() {
        assert_eq!(Decibels::new(-8.6).to_string(), "-8.6 dB");
        assert_eq!(Decibels::new(0.5).to_string(), "+0.5 dB");
    }
}
