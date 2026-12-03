//! One-way named pipe servers.

use std::fs::File;
use std::io;
use std::os::windows::io::{FromRawHandle, RawHandle};

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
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

/// A connected client.
#[derive(Debug)]
pub struct Client {
    /// This side of the pipe. It reads or writes depending on the pipe's [`Direction`];
    /// dropping it disconnects the client.
    pub pipe: File,
    /// The process on the other side (0 if Windows did not say).
    pub process_id: u32,
}

/// Creates one instance of the pipe `name` and waits until a client connects.
///
/// Remote clients are refused: only processes on this computer can connect.
/// Call again to wait for the next client.
///
/// # Errors
///
/// Fails if the pipe cannot be created or the client vanished while connecting.
pub fn accept(name: &str, direction: Direction) -> io::Result<Client> {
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
    let pipe = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
    // SAFETY: `handle` stays valid while `pipe` lives; synchronous connect, no OVERLAPPED.
    if let Err(error) = unsafe { ConnectNamedPipe(handle, None) }
        // The client connected between create and connect: that is success.
        && error.code() != ERROR_PIPE_CONNECTED.to_hresult()
    {
        return Err(io::Error::from_raw_os_error(error.code().0 & 0xFFFF));
    }
    let mut process_id = 0;
    // SAFETY: `handle` is a connected pipe server handle; the out-pointer is a valid local.
    // On failure the id stays 0.
    let _ = unsafe { GetNamedPipeClientProcessId(handle, &raw mut process_id) };
    Ok(Client { pipe, process_id })
}
