//! One-way named pipe servers.

use std::fs::File;
use std::io;
use std::os::windows::io::{FromRawHandle, RawHandle};

use windows::Win32::Foundation::{ERROR_PIPE_CONNECTED, HLOCAL, INVALID_HANDLE_VALUE, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND, PIPE_ACCESS_OUTBOUND,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_core::{HSTRING, w};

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

/// A named pipe that only this user's programs, on this computer, can open.
#[derive(Debug)]
pub struct PipeServer {
    name: HSTRING,
    direction: Direction,
    access: OwnerOnly,
    /// Whether the name is this process's already. Until then, a pipe someone else created
    /// under it is an error, not one to join.
    owned: bool,
}

impl PipeServer {
    /// Prepares a server for the pipe `name`. [`accept`](Self::accept) creates it.
    ///
    /// # Errors
    ///
    /// Fails only if Windows cannot build the access rules.
    pub fn new(name: &str, direction: Direction) -> io::Result<Self> {
        Ok(Self {
            name: HSTRING::from(name),
            direction,
            access: OwnerOnly::new()?,
            owned: false,
        })
    }

    /// Waits until a client connects. Call again to wait for the next one.
    ///
    /// # Errors
    ///
    /// Fails if the pipe cannot be created (another program has its name, for example) or the
    /// client vanished while connecting. It is fine to try again.
    pub fn accept(&mut self) -> io::Result<Client> {
        let mut mode = match self.direction {
            Direction::Outbound => PIPE_ACCESS_OUTBOUND,
            Direction::Inbound => PIPE_ACCESS_INBOUND,
        };
        if !self.owned {
            mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        let attributes = self.access.attributes();
        // SAFETY: the name is NUL-terminated, and the attributes point at a descriptor `self`
        // keeps alive.
        let handle = unsafe {
            CreateNamedPipeW(
                &self.name,
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                BUFFER,
                BUFFER,
                0,
                Some(&raw const attributes),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `handle` is a valid pipe handle owned by nobody else; the File takes ownership
        // and closes it on drop.
        let pipe = unsafe { File::from_raw_handle(handle.0 as RawHandle) };
        // SAFETY: `handle` stays valid while `pipe` lives; synchronous connect, no OVERLAPPED.
        let connected = unsafe { ConnectNamedPipe(handle, None) };
        if let Err(error) = connected
            // The client connected between create and connect: that is success.
            && error.code() != ERROR_PIPE_CONNECTED.to_hresult()
        {
            return Err(error.into());
        }
        self.owned = true;
        let mut process_id = 0;
        // SAFETY: `handle` is a connected pipe server handle; the out-pointer is a valid local.
        // On failure the id stays 0.
        let _ = unsafe { GetNamedPipeClientProcessId(handle, &raw mut process_id) };
        Ok(Client { pipe, process_id })
    }
}

/// Access rules that let in only whoever owns the object: the user running this program.
/// Windows' default would also let everyone else on the computer read it.
#[derive(Debug)]
struct OwnerOnly(PSECURITY_DESCRIPTOR);

// SAFETY: the descriptor is never written after `new`, and is freed only once, in Drop.
unsafe impl Send for OwnerOnly {}

impl OwnerOnly {
    fn new() -> io::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: a constant, valid string (a protected list with one entry: the owner, all
        // rights) and a valid out-pointer.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:P(A;;GA;;;OW)"),
                SDDL_REVISION_1,
                &raw mut descriptor,
                None,
            )
        }?;
        Ok(Self(descriptor))
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for OwnerOnly {
    fn drop(&mut self) {
        // SAFETY: the descriptor came from the conversion in `new`, which asks for LocalFree.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::thread;

    use super::*;

    fn name(test: &str) -> String {
        format!(r"\\.\pipe\stapes-test-{}-{test}", std::process::id())
    }

    /// Opens the client's side, once the server is waiting for it.
    fn connect(name: &str) -> File {
        loop {
            match File::open(name) {
                Ok(pipe) => return pipe,
                Err(_) => thread::yield_now(),
            }
        }
    }

    #[test]
    fn the_same_user_reads_what_the_server_writes_one_client_after_another() {
        let name = name("clients");
        let mut server = PipeServer::new(&name, Direction::Outbound).unwrap();
        for greeting in [b"first", b"again"] {
            let client = thread::spawn({
                let name = name.clone();
                move || {
                    let mut heard = [0; 5];
                    connect(&name).read_exact(&mut heard).unwrap();
                    heard
                }
            });
            let mut accepted = server.accept().unwrap();
            assert_eq!(accepted.process_id, std::process::id());
            accepted.pipe.write_all(greeting).unwrap();
            assert_eq!(&client.join().unwrap(), greeting);
        }
    }

    #[test]
    fn a_name_someone_else_took_is_refused() {
        let name = name("taken");
        let mut first = PipeServer::new(&name, Direction::Outbound).unwrap();
        let client = thread::spawn({
            let name = name.clone();
            move || connect(&name)
        });
        let _held = first.accept().unwrap();
        let _client = client.join().unwrap();
        let mut second = PipeServer::new(&name, Direction::Outbound).unwrap();
        assert!(second.accept().is_err());
    }
}
