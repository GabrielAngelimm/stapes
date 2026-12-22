//! Which program the player is using, how to show something without getting in its way, and how
//! large the player likes it.

use std::ffi::c_void;

use windows::UI::ViewManagement::UISettings;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId, SW_HIDE, SW_SHOWNA, ShowWindow,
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

/// Shows a window without making it the active one, so the keyboard stays with the program the
/// player is using. Its style alone (`WS_EX_NOACTIVATE`) only says so for a click on it.
pub fn show_inactive(window: *mut c_void) {
    // SAFETY: a plain call, and Windows checks the handle.
    let _ = unsafe { ShowWindow(HWND(window), SW_SHOWNA) };
}

/// Hides a window.
pub fn hide(window: *mut c_void) {
    // SAFETY: as above.
    let _ = unsafe { ShowWindow(HWND(window), SW_HIDE) };
}

/// How much larger the player asked Windows to show text, from 1 to 2.25. It is "Text size", in
/// the accessibility settings.
#[must_use]
pub fn text_scale() -> f64 {
    UISettings::new()
        .and_then(|settings| settings.TextScaleFactor())
        .unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WS_EX_NOACTIVATE, WS_POPUP,
    };

    use super::*;

    #[test]
    fn windows_says_how_large_text_is() {
        let settings = UISettings::new().unwrap();
        assert!((1.0..=2.25).contains(&settings.TextScaleFactor().unwrap()));
    }

    #[test]
    fn showing_something_does_not_take_the_keyboard() {
        // Of one pixel, and far from any screen.
        let (far, tiny) = (-32_000, 1);
        // SAFETY: a plain window of a class that comes with Windows, destroyed by this thread.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_POPUP,
                far,
                far,
                tiny,
                tiny,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            show_inactive(window.0);
            assert!(IsWindowVisible(window).as_bool());
            assert_ne!(GetActiveWindow(), window);
            hide(window.0);
            assert!(!IsWindowVisible(window).as_bool());
            DestroyWindow(window).unwrap();
        }
    }
}
