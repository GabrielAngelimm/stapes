//! Windows shell integration for the Stapes engine.
//!
//! - [`pipe`]: one-way named pipe servers for talking to the interface process.
//! - [`tray`]: the notification-area icon, with its three states and menu.
//!
//! Like `stapes-audio-win`, this crate wraps unsafe Win32 calls behind a small
//! safe surface so the engine itself stays free of `unsafe`.

pub mod pipe;
pub mod tray;
