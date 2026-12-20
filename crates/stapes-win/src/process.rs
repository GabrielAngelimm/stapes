//! Which program a process is running.

use std::fs;
use std::path::Path;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_core::PWSTR;

/// Longest path Windows returns for a process image (`\\?\` paths included).
const MAX_IMAGE_PATH: usize = 32_768;

/// The full path of a process's executable, such as
/// `D:\SteamLibrary\steamapps\common\Hades II\Ship\Hades2.exe`.
///
/// Opens the process with the narrowest right Windows offers
/// (`PROCESS_QUERY_LIMITED_INFORMATION`): it can read the image name and
/// nothing else. Returns `None` for processes that exited or that Windows
/// protects.
#[must_use]
pub fn executable_path(process_id: u32) -> Option<String> {
    let mut buffer = vec![0_u16; MAX_IMAGE_PATH];
    let mut length = u32::try_from(buffer.len()).ok()?;
    // SAFETY: plain Win32 call; the handle is closed right after the only use of it.
    let handle =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    // SAFETY: `buffer` is valid for `length` UTF-16 units and outlives the call; Windows writes
    // the path and updates `length` to the number of units written.
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
    };
    // SAFETY: `handle` came from OpenProcess above and is closed exactly once.
    let _ = unsafe { CloseHandle(handle) };

    result.ok()?;
    let length = usize::try_from(length).ok()?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// Whether a process is running the program at `executable`, however each path is written.
pub(crate) fn runs(process_id: u32, executable: &Path) -> bool {
    let Some(running) = executable_path(process_id) else {
        return false;
    };
    match (fs::canonicalize(running), fs::canonicalize(executable)) {
        (Ok(running), Ok(executable)) => running == executable,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process;

    use super::*;

    #[test]
    fn a_process_runs_its_own_program_and_no_other() {
        let this = env::current_exe().unwrap();
        assert!(runs(process::id(), &this));
        assert!(!runs(process::id(), &this.with_file_name("another.exe")));
        assert!(!runs(process::id(), Path::new(r"C:\Windows\explorer.exe")));
    }

    #[test]
    fn a_process_that_does_not_exist_runs_nothing() {
        // Windows never gives out this number.
        assert_eq!(executable_path(u32::MAX), None);
    }
}
