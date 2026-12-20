//! What Stapes knows about a game's loudness.

use crate::units::Lufs;

/// How loud a game is, as far as Stapes heard it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// The game's loudness.
    pub loudness: Lufs,
    /// Whether this is the last word. If not, it already counts, but the game may only have
    /// been heard in a quiet menu: it is worth listening until it plays louder.
    pub is_final: bool,
}
