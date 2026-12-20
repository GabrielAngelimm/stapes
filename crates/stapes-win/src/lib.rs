//! Windows shell integration for the Stapes engine.
//!
//! - [`instance`]: one running copy per Windows session.
//! - [`memory`]: staying in memory while idle, to answer in time.
//! - [`notifications`]: whether the player can be interrupted right now.
//! - [`pipe`]: one-way named pipe servers for talking to the interface process.
//! - [`tray`]: the notification-area icon and its menu.
//!
//! Like `stapes-audio-win`, this crate wraps unsafe Win32 calls behind a small
//! safe surface so the programs themselves stay free of `unsafe`.

pub mod instance;
pub mod memory;
pub mod notifications;
pub mod pipe;
pub mod tray;

use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;

/// Which Windows session this process runs in. Two people signed in on the same PC are in
/// different ones, each with their own Stapes.
#[must_use]
pub fn session_id() -> u32 {
    let mut session = 0;
    // SAFETY: the out-pointer is a valid local. It cannot fail for the calling process.
    let _ = unsafe { ProcessIdToSessionId(std::process::id(), &raw mut session) };
    session
}
