//! Starting with Windows, through the current user's `Run` key.
//!
//! No administrator rights and no scheduled task: the same mechanism every
//! tray app uses, visible and switchable in Task Manager > Startup apps. What
//! the player turns off there stays off until they turn it on, there or in
//! Stapes.

use std::env;
use std::io;

use crate::args;

/// Where Windows looks for programs to start at sign-in, for this user only.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Windows takes note of the entries turned off in Task Manager. They stay in [`RUN_KEY`].
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The entry's name, as Task Manager shows it.
const ENTRY: &str = "Stapes";

/// Whether there is a startup entry.
pub(crate) fn is_on() -> bool {
    windows_registry::CURRENT_USER
        .open(RUN_KEY)
        .and_then(|key| key.get_string(ENTRY))
        .is_ok()
}

/// Whether the player turned Stapes off in Task Manager.
pub(crate) fn is_blocked() -> bool {
    windows_registry::CURRENT_USER
        .open(APPROVED_KEY)
        .and_then(|key| key.get_value(ENTRY))
        .is_ok_and(|approval| is_off(&approval))
}

/// Windows writes a few bytes for each entry, and the first is odd for one that is off.
fn is_off(approval: &[u8]) -> bool {
    approval.first().is_some_and(|state| state % 2 == 1)
}

/// Undoes what the player did in Task Manager, because they turned it on in Stapes.
///
/// # Errors
///
/// Fails if Windows refuses to change it.
pub(crate) fn unblock() -> io::Result<()> {
    if is_blocked() {
        windows_registry::CURRENT_USER
            .create(APPROVED_KEY)?
            .remove_value(ENTRY)?;
    }
    Ok(())
}

/// Creates or removes the startup entry. An entry that is there already follows this
/// executable if it moved.
///
/// # Errors
///
/// Fails if Windows does not say where this executable is or refuses to change the entry.
pub(crate) fn set(starts_with_windows: bool) -> io::Result<()> {
    let key = windows_registry::CURRENT_USER.create(RUN_KEY)?;
    let entry = key.get_string(ENTRY).ok();
    if starts_with_windows {
        let command = format!("\"{}\" {}", env::current_exe()?.display(), args::BACKGROUND);
        if entry.as_ref() != Some(&command) {
            key.set_string(ENTRY, &command)?;
            tracing::info!("Stapes will start with Windows");
        }
    } else if entry.is_some() {
        key.remove_value(ENTRY)?;
        tracing::info!("Stapes will no longer start with Windows");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_task_manager_turned_off_is_told_from_what_it_turned_on() {
        // As Task Manager writes them, with the time it was turned off.
        let off = [3, 0, 0, 0, 0x5e, 0x1a, 0x7c, 0x21, 0x9b, 0x4d, 0xdc, 1];
        assert!(is_off(&off));
        assert!(!is_off(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!is_off(&[]));
    }
}
