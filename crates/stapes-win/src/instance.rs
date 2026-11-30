//! Making sure only one copy of a program runs per Windows session.

use std::io;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows_core::HSTRING;

/// Held by the one running copy. Dropping it lets another copy start.
#[derive(Debug)]
pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateMutexW in `acquire` and is closed exactly once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Claims the name for this process, or returns `None` if another copy already holds it.
///
/// Use a `Local\` name to scope it to the current Windows session.
///
/// # Errors
///
/// Fails only if Windows cannot create the mutex at all.
pub fn acquire(name: &str) -> io::Result<Option<InstanceGuard>> {
    // SAFETY: plain Win32 call with a valid name; default security; not taking ownership.
    let handle =
        unsafe { CreateMutexW(None, false, &HSTRING::from(name)) }.map_err(io::Error::other)?;
    // SAFETY: reads the error code CreateMutexW just set on this thread.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: we own this handle and will not use it again.
        let _ = unsafe { CloseHandle(handle) };
        return Ok(None);
    }
    Ok(Some(InstanceGuard(handle)))
}
