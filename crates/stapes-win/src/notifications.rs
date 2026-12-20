//! Whether it is a good moment to show a notification.

use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState,
};

/// Whether a full-screen game, a presentation or someone's first hour on this Windows means the
/// player must not be interrupted. Do Not Disturb is not among the reasons: Windows has no
/// documented way to ask about it.
///
/// When Windows cannot tell, the answer is "busy": skipping a notice is always better than
/// covering a game.
#[must_use]
pub fn player_is_busy() -> bool {
    // SAFETY: plain shell query with no arguments.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(state) => [
            QUNS_BUSY,
            QUNS_RUNNING_D3D_FULL_SCREEN,
            QUNS_PRESENTATION_MODE,
            QUNS_QUIET_TIME,
        ]
        .contains(&state),
        Err(_) => true,
    }
}
