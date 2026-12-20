//! Making sure only one copy of a program runs per Windows session.

use std::io;

use windows::Win32::Foundation::{
    CloseHandle, E_ACCESSDENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE,
};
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
    let name = HSTRING::from(name);
    // SAFETY: a plain call with a name that outlives it, default security and no ownership.
    let handle = match unsafe { CreateMutexW(None, false, &name) } {
        Ok(handle) => handle,
        // Held by a copy running as administrator, out of reach for this one.
        Err(error) if error.code() == E_ACCESSDENIED => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    // SAFETY: reads the error code CreateMutexW just set on this thread.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: we own this handle and will not use it again.
        let _ = unsafe { CloseHandle(handle) };
        return Ok(None);
    }
    Ok(Some(InstanceGuard(handle)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_one_holder_at_a_time() {
        let name = format!(r"Local\StapesTest{}", std::process::id());
        let holder = acquire(&name).unwrap();
        assert!(holder.is_some());
        assert!(acquire(&name).unwrap().is_none());
        drop(holder);
        assert!(acquire(&name).unwrap().is_some());
    }
}
