//! Keeping a background program in memory.

use std::io;

use windows::Win32::System::Memory::{QUOTA_LIMITS_HARDWS_MIN_ENABLE, SetProcessWorkingSetSizeEx};
use windows::Win32::System::Threading::GetCurrentProcess;

/// Stops Windows from taking this process below `at_least` bytes of memory.
///
/// Windows moves a program that sleeps for hours out to disk, and bringing it back costs tens
/// of milliseconds exactly when the engine has less than one to act. It may still use more:
/// up to `up_to` is left for Windows to manage as usual.
///
/// # Errors
///
/// Fails if this account is not allowed to reserve memory, which standard accounts are.
pub fn keep_resident(at_least: usize, up_to: usize) -> io::Result<()> {
    // SAFETY: changes only this process, through the pseudo-handle that is always valid.
    unsafe {
        SetProcessWorkingSetSizeEx(
            GetCurrentProcess(),
            at_least,
            up_to,
            QUOTA_LIMITS_HARDWS_MIN_ENABLE,
        )
    }
    .map_err(io::Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_standard_account_may_reserve_a_few_megabytes() {
        keep_resident(4 << 20, 64 << 20).unwrap();
    }
}
