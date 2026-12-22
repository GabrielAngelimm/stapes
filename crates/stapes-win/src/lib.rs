//! What the two Stapes programs need from Windows besides audio.
//!
//! - [`instance`]: one running copy per Windows session.
//! - [`memory`]: staying in memory while idle, to answer in time.
//! - [`notifications`]: whether the player can be interrupted right now.
//! - [`placement`]: where a window is, to open it there again.
//! - [`priority`]: going ahead of busy programs, to answer in time.
//! - [`pipe`]: the one-way named pipes the two programs talk through.
//! - [`process`]: which program a process is running.
//! - [`tray`]: the notification-area icon and its menu.
//! - [`window`]: which program the player is using, and staying out of its way.
//!
//! Like `stapes-audio-win`, this crate wraps unsafe Win32 calls behind a small
//! safe surface so the programs themselves stay free of `unsafe`.

pub mod instance;
pub mod memory;
pub mod notifications;
pub mod pipe;
pub mod placement;
pub mod priority;
pub mod process;
pub mod tray;
pub mod window;

use std::io;

use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::UI::Shell::{SetCurrentProcessExplicitAppUserModelID, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{HSTRING, PCWSTR, w};

/// Which Windows session this process runs in. Two people signed in on the same PC are in
/// different ones, each with their own Stapes.
#[must_use]
pub fn session_id() -> u32 {
    let mut session = 0;
    // SAFETY: the out-pointer is a valid local. It cannot fail for the calling process.
    let _ = unsafe { ProcessIdToSessionId(std::process::id(), &raw mut session) };
    session
}

/// Makes the windows this process opens part of the app `id`. Pinning one to the taskbar then
/// pins the app's shortcut in the Start menu, the one with the same id, and not this program.
///
/// Has to be called before the first window.
///
/// # Errors
///
/// Fails if Windows does not take the id.
pub fn set_app_id(id: &str) -> io::Result<()> {
    // SAFETY: a plain call with a NUL-terminated string, which Windows copies.
    Ok(unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) }?)
}

/// Opens a web page in the browser the player uses.
///
/// # Errors
///
/// Fails if Windows does not open it, as when there is no browser.
pub fn open_page(address: &str) -> io::Result<()> {
    let nothing = PCWSTR::null();
    let address = HSTRING::from(address);
    // SAFETY: a plain call with NUL-terminated strings, which Windows copies.
    let answer =
        unsafe { ShellExecuteW(None, w!("open"), &address, nothing, nothing, SW_SHOWNORMAL) };
    // It pretends to be a handle, for programs from before Windows 95. Up to 32, it is an error.
    if answer.0 as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
