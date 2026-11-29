//! Strongly typed audio units.
//!
//! A loudness reading ([`Lufs`]) and a gain ([`Decibels`]) are both plain
//! numbers on the wire, but mixing them up is a real bug. Newtypes make the
//! compiler catch it: the only way to get a gain from two loudness values is
//! to subtract them.

use core::fmt;
use core::ops::{Add, Neg, Sub};

/// Smallest amplitude considered audible when converting to decibels (−120 dB).
const AMPLITUDE_FLOOR: f32 = 1e-6;

/// A relative level or gain, in decibels.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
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

    /// Converts to the linear amplitude scalar used by the Windows volume mixer.
    ///
    /// Gains at or below 0 dB map to `0.0..=1.0`.
    #[must_use]
    pub fn to_amplitude(self) -> f32 {
        10_f32.powf(self.0 / 20.0)
    }

    /// Converts a linear amplitude scalar back to decibels.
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
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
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
    fn display_uses_explicit_sign() {
        assert_eq!(Decibels::new(-8.6).to_string(), "-8.6 dB");
        assert_eq!(Decibels::new(0.5).to_string(), "+0.5 dB");
    }
}
