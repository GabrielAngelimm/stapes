use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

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
    // SAFETY: plain Win32 call; the handle is closed below on every path.
    let handle =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;

    let mut buffer = vec![0_u16; MAX_IMAGE_PATH];
    let mut length = u32::try_from(buffer.len()).ok()?;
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
