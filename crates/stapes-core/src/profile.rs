//! What Stapes knows about how loud a game is.

use crate::units::Lufs;

/// Where a loudness profile came from. Shown to the user and used to decide
/// which profile wins when there is more than one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ProfileSource {
    /// Aggregated from other players' measurements.
    Community {
        /// How many measurements the median was taken from.
        measurements: u32,
    },
    /// Measured on this computer.
    Measured,
}

/// The typical loudness of a game, used to compute its gain.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LoudnessProfile {
    /// Integrated loudness of the game's menu and gameplay.
    pub loudness: Lufs,
    /// Where the reading came from.
    pub source: ProfileSource,
}

impl LoudnessProfile {
    /// A profile measured on this computer.
    #[must_use]
    pub const fn measured(loudness: Lufs) -> Self {
        Self {
            loudness,
            source: ProfileSource::Measured,
        }
    }

    /// A profile from the community database.
    #[must_use]
    pub const fn community(loudness: Lufs, measurements: u32) -> Self {
        Self {
            loudness,
            source: ProfileSource::Community { measurements },
        }
    }

    /// Picks the profile to trust: a local measurement always beats the
    /// community, because it reflects this player's hardware and settings.
    #[must_use]
    pub fn preferred(local: Option<Self>, community: Option<Self>) -> Option<Self> {
        local.or(community)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_measurement_beats_community() {
        let local = LoudnessProfile::measured(Lufs::new(-14.0));
        let community = LoudnessProfile::community(Lufs::new(-12.4), 2418);
        assert_eq!(
            LoudnessProfile::preferred(Some(local), Some(community)),
            Some(local)
        );
    }

    #[test]
    fn community_fills_in_when_nothing_was_measured() {
        let community = LoudnessProfile::community(Lufs::new(-12.4), 2418);
        assert_eq!(
            LoudnessProfile::preferred(None, Some(community)),
            Some(community)
        );
    }
}
