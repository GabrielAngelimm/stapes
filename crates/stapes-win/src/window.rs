//! Which program the player is using.

use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId,
};
use windows_core::{PCWSTR, w};

/// The process of the window in front, or `None` while there is none.
///
/// Windows shows its Settings and the apps of its store inside a frame, which belongs to another
/// process. What counts is the app in it.
#[must_use]
pub fn process_in_front() -> Option<u32> {
    // SAFETY: a plain query with no arguments.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let app = w!("Windows.UI.Core.CoreWindow");
    // SAFETY: a plain search among the children of `window`, by the name of their class. It is
    // fine if the window is gone by now: then there is nothing to find.
    let framed = unsafe { FindWindowExW(Some(window), None, app, PCWSTR::null()) };
    let mut process_id = 0;
    // SAFETY: as above, and the out-pointer is a valid local.
    unsafe { GetWindowThreadProcessId(framed.unwrap_or(window), Some(&raw mut process_id)) };
    (process_id != 0).then_some(process_id)
}
