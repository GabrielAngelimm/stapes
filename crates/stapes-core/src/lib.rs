//! Domain core of Stapes.
//!
//! This crate decides *what* should happen to a game's volume. It never talks
//! to Windows, Steam, a database or the network: it receives facts (a session
//! started, a loudness reading arrived, time passed) and returns [`Effect`]s
//! that the engine executes. This "functional core, imperative shell" split
//! keeps every rule deterministic and testable without a running game.
//!
//! [`Effect`]: session::Effect

pub mod game;
pub mod policy;
pub mod profile;
pub mod session;
pub mod units;

pub use game::{ExecutableName, GameId, ParseGameIdError, SteamAppId};
pub use policy::{Adjustment, GainPolicy, Mode, Reference};
pub use profile::{LoudnessProfile, ProfileSource};
pub use session::{Effect, Phase, Session, SessionId, Timing};
pub use units::{Decibels, Lufs};
