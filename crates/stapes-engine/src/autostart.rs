//! Starting with Windows, through the current user's `Run` key.
//!
//! No administrator rights and no scheduled task: the same mechanism every
//! tray app uses, visible and switchable in Task Manager > Startup apps.

use std::env;
use std::io;

use crate::args;

/// Where Windows looks for programs to start at sign-in, for this user only.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The entry's name, as Task Manager shows it.
const ENTRY: &str = "Stapes";

/// Whether there is a startup entry.
pub(crate) fn is_on() -> bool {
    windows_registry::CURRENT_USER
        .open(RUN_KEY)
        .and_then(|key| key.get_string(ENTRY))
        .is_ok()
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
            tracing::info!(%command, "Stapes will start with Windows");
        }
    } else if entry.is_some() {
        key.remove_value(ENTRY)?;
        tracing::info!("Stapes will no longer start with Windows");
    }
    Ok(())
}
