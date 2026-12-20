//! What Stapes knows about a game's loudness.

use crate::units::Lufs;

/// How loud a game is, as far as Stapes heard it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The game's loudness.
    pub loudness: Lufs,
    /// Whether this is the last word. If not, it counts while the game is open, but the game may
    /// only have been heard in a quiet menu: it is worth listening until it plays louder.
    pub is_final: bool,
}

impl Reading {
    /// A reading there is nothing to add to.
    #[must_use]
    pub const fn last_word(loudness: Lufs) -> Self {
        Self {
            loudness,
            is_final: true,
        }
    }
}
