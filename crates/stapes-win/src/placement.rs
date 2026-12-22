//! Where a window is, to put it there again the next time it opens.

use std::ffi::c_void;
use std::io;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED,
    SetWindowPlacement, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
};

/// The edges of a window while it is not maximized, in pixels, and whether it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    /// Whether it fills the screen or, while minimized, goes back to filling it.
    pub is_maximized: bool,
}

/// Where the window with this handle is or, if it is maximized, where it would go back to.
///
/// # Errors
///
/// Fails if the window does not exist.
pub fn of(window: *mut c_void) -> io::Result<Placement> {
    let mut placement = empty();
    // SAFETY: Windows checks the handle, and the out-pointer is a valid local with its size set.
    unsafe { GetWindowPlacement(HWND(window), &raw mut placement) }?;
    let edges = placement.rcNormalPosition;
    Ok(Placement {
        left: edges.left,
        top: edges.top,
        right: edges.right,
        bottom: edges.bottom,
        is_maximized: match SHOW_WINDOW_CMD(placement.showCmd.cast_signed()) {
            SW_SHOWMINIMIZED => placement.flags.contains(WPF_RESTORETOMAXIMIZED),
            state => state == SW_SHOWMAXIMIZED,
        },
    })
}

/// Puts a hidden window there, not maximized yet, and keeps it hidden. If the screen it was on
/// is gone, Windows brings it into view on another one.
///
/// # Errors
///
/// Fails if the window does not exist.
pub fn restore(window: *mut c_void, to: Placement) -> io::Result<()> {
    let placement = WINDOWPLACEMENT {
        showCmd: SW_HIDE.0.cast_unsigned(),
        rcNormalPosition: RECT {
            left: to.left,
            top: to.top,
            right: to.right,
            bottom: to.bottom,
        },
        ..empty()
    };
    // Twice, because arriving on a screen with another scale resizes the window.
    for _ in 0..2 {
        // SAFETY: Windows checks the handle, and the placement is a valid local with its size set.
        unsafe { SetWindowPlacement(HWND(window), &raw const placement) }?;
    }
    Ok(())
}

fn empty() -> WINDOWPLACEMENT {
    WINDOWPLACEMENT {
        // The size of a small struct fits in 32 bits.
        #[allow(clippy::cast_possible_truncation)]
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..WINDOWPLACEMENT::default()
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WINDOW_EX_STYLE, WINDOW_STYLE,
        WS_MAXIMIZE, WS_OVERLAPPEDWINDOW,
    };
    use windows_core::w;

    use super::*;

    /// A window of this thread that never shows up.
    struct Hidden(HWND);

    impl Hidden {
        fn open() -> Self {
            Self::with(WINDOW_STYLE::default())
        }

        fn with(style: WINDOW_STYLE) -> Self {
            let (class, name) = (w!("STATIC"), w!("Stapes"));
            // SAFETY: a plain window of a class that comes with Windows.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class,
                    name,
                    WS_OVERLAPPEDWINDOW | style,
                    0,
                    0,
                    640,
                    480,
                    None,
                    None,
                    None,
                    None,
                )
            };
            Self(window.unwrap())
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            // SAFETY: created by this thread and destroyed only here.
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    #[test]
    fn a_window_goes_back_to_where_it_was_without_showing_up() {
        let place = Placement {
            left: 60,
            top: 40,
            right: 760,
            bottom: 540,
            is_maximized: false,
        };
        let window = Hidden::open();
        assert_ne!(of(window.0.0).unwrap(), place);
        restore(window.0.0, place).unwrap();
        assert_eq!(of(window.0.0).unwrap(), place);
        // SAFETY: a plain query.
        assert!(!unsafe { IsWindowVisible(window.0) }.as_bool());
    }

    #[test]
    fn a_window_from_a_screen_that_is_gone_comes_into_view() {
        let window = Hidden::open();
        let gone = Placement {
            left: 90_000,
            top: 90_000,
            right: 90_700,
            bottom: 90_500,
            is_maximized: false,
        };
        restore(window.0.0, gone).unwrap();
        let place = of(window.0.0).unwrap();
        assert!(place.left < 90_000 && place.top < 90_000, "{place:?}");
    }

    #[test]
    fn a_maximized_window_is_told_from_one_that_only_fills_the_screen() {
        assert!(!of(Hidden::open().0.0).unwrap().is_maximized);
        assert!(of(Hidden::with(WS_MAXIMIZE).0.0).unwrap().is_maximized);
    }

    #[test]
    fn a_window_that_does_not_exist_is_nowhere() {
        assert!(of(std::ptr::null_mut()).is_err());
    }
}
