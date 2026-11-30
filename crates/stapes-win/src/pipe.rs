//! One-way named pipe servers.

use std::fs::File;
use std::io;
use std::os::windows::io::{FromRawHandle, RawHandle};

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_core::HSTRING;

/// Which way data flows, seen from this (the server) side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The server writes, the client reads.
    Outbound,
    /// The client writes, the server reads.
    Inbound,
}

/// Buffer size Windows reserves for each direction of the pipe.
const BUFFER: u32 = 64 * 1024;

/// Creates one instance of the pipe `name` and waits until a client connects.
///
/// Remote clients are refused: only processes on this computer can connect.
/// The returned file reads or writes depending on `direction`; dropping it
/// disconnects the client. Call again to wait for the next client.
///
/// # Errors
///
/// Fails if the pipe cannot be created or the client vanished while connecting.
pub fn accept(name: &str, direction: Direction) -> io::Result<File> {
    let access = match direction {
        Direction::Outbound => PIPE_ACCESS_OUTBOUND,
        Direction::Inbound => PIPE_ACCESS_INBOUND,
    };
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: plain Win32 call with a valid, NUL-terminated name; a null security descriptor
    // means the default one (current user and administrators).
    let handle = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(name),
            access,
            mode,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            None,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` is a valid pipe handle owned by nobody else; the File takes ownership and
    // closes it on drop.
    let file = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
    // SAFETY: `handle` stays valid while `file` lives; synchronous connect, no OVERLAPPED.
    match unsafe { ConnectNamedPipe(handle, None) } {
        Ok(()) => Ok(file),
        // The client connected between create and connect: that is success.
        Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(file),
        Err(error) => Err(io::Error::from_raw_os_error(error.code().0 & 0xFFFF)),
    }
}
