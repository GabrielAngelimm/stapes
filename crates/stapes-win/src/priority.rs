//! Going ahead of busy programs.

use std::io;

use windows::Win32::System::Threading::{GetCurrentProcess, HIGH_PRIORITY_CLASS, SetPriorityClass};

/// Puts this process ahead of the programs that keep every core busy, such as a game that loads.
///
/// Only for a program that wakes up for a moment and goes back to sleep: while it works, the
/// others wait. What it opens does not inherit this.
///
/// # Errors
///
/// Fails if Windows refuses, which it does not for the calling process.
pub fn go_first() -> io::Result<()> {
    // SAFETY: changes only this process, through the pseudo-handle that is always valid.
    unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) }.map_err(io::Error::from)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use windows::Win32::System::Threading::GetPriorityClass;

    use super::*;

    #[test]
    fn it_goes_first_and_what_it_opens_does_not() {
        go_first().unwrap();
        // SAFETY: only reads, through the pseudo-handle that is always valid.
        let class = unsafe { GetPriorityClass(GetCurrentProcess()) };
        assert_eq!(class, HIGH_PRIORITY_CLASS.0);

        let ask = "(Get-Process -Id $PID).PriorityClass";
        let answer = Command::new("powershell")
            .args(["-NoProfile", "-Command", ask])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&answer.stdout).trim(), "Normal");
    }
}
