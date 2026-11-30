//! Starting with Windows, through the current user's `Run` key.
//!
//! No administrator rights and no scheduled task: the same mechanism every
//! tray app uses, visible and switchable in Task Manager > Startup apps.

use std::path::Path;

/// Where Windows looks for programs to start at sign-in, for this user only.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The entry's name, as Task Manager shows it.
const ENTRY: &str = "Stapes";

/// Points the startup entry at `engine`, creating it if needed.
///
/// Called on every normal start, so the entry follows the engine if it moves.
///
/// # Errors
///
/// Fails if the registry key cannot be written.
pub(crate) fn enable(engine: &Path) -> windows_registry::Result<()> {
    let command = format!("\"{}\"", engine.display());
    let key = windows_registry::CURRENT_USER.create(RUN_KEY)?;
    if key.get_string(ENTRY).ok().as_deref() != Some(command.as_str()) {
        key.set_string(ENTRY, &command)?;
        tracing::info!(%command, "Stapes will start with Windows");
    }
    Ok(())
}

/// Removes the startup entry, if present.
///
/// # Errors
///
/// Fails if the registry key exists but cannot be changed.
pub(crate) fn disable() -> windows_registry::Result<()> {
    let key = windows_registry::CURRENT_USER.create(RUN_KEY)?;
    if key.get_string(ENTRY).is_ok() {
        key.remove_value(ENTRY)?;
        tracing::info!("Stapes will no longer start with Windows");
    }
    Ok(())
}
