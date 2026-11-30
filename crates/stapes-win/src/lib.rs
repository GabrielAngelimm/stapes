//! Windows shell integration for the Stapes engine.
//!
//! - [`instance`]: one running copy per Windows session.
//! - [`notifications`]: whether the player can be interrupted right now.
//! - [`pipe`]: one-way named pipe servers for talking to the interface process.
//! - [`tray`]: the notification-area icon, with its three states and menu.
//!
//! Like `stapes-audio-win`, this crate wraps unsafe Win32 calls behind a small
//! safe surface so the engine itself stays free of `unsafe`.

pub mod instance;
pub mod notifications;
pub mod pipe;
pub mod tray;
