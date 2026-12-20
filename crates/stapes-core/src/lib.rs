//! Domain core of Stapes.
//!
//! This crate decides *what* should happen to a game's volume. It never talks
//! to Windows, Steam, a database or the network: it receives facts (a session
//! started, a loudness reading arrived, time passed) and answers with the gain
//! the engine must set. This "functional core, imperative shell" split keeps
//! every rule deterministic and testable without a running game.

mod game;
mod policy;
mod reading;
mod session;
mod units;

pub use game::{ExecutableName, GameId, ParseGameIdError, SteamAppId};
pub use policy::{Adjustment, GainPolicy, Reference};
pub use reading::Reading;
pub use session::{Phase, Session, SessionId, Timing};
pub use units::{Decibels, Lufs, Volume};
