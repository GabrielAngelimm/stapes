//! Loudness measurement (EBU R128 / ITU-R BS.1770).
//!
//! - [`LoudnessMeter`]: the standard's meter. The heavy lifting is done by the `ebur128`
//!   crate, a Rust port of the reference `libebur128`; this adds the Stapes units and a
//!   smaller, harder-to-misuse surface.
//! - [`GameMeter`]: how loud a *game* is, which is not the same as how loud everything it
//!   played was. It decides what counts and when there is enough of it.

mod game;
mod meter;

pub use game::GameMeter;
pub use meter::{Format, LoudnessError, LoudnessMeter};

#[cfg(test)]
mod signal;
