//! One-way named pipes: the side that serves one, and the side that opens it.

use std::fs::{File, OpenOptions};
use std::io;
use std::mem;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, RawHandle};
use std::path::Path;

use windows::Win32::Foundation::{
    ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, PIPE_ACCESS_INBOUND,
    PIPE_ACCESS_OUTBOUND, SECURITY_IDENTIFICATION,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows_core::{HSTRING, w};

use crate::process;

/// Which way data flows, seen from the side that serves the pipe.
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
    access: Access,
    /// The end the next client connects to. There always is one, so the name never becomes
    /// free for another program to take.
    next: File,
}

impl PipeServer {
    /// Creates the pipe `name`: from here on, clients can connect.
    ///
    /// # Errors
    ///
    /// Fails if the name is taken already.
    pub fn new(name: &str, direction: Direction) -> io::Result<Self> {
        let name = HSTRING::from(name);
        let access = Access::owner_only()?;
        let next = create(&name, direction, &access, FILE_FLAG_FIRST_PIPE_INSTANCE)?;
        Ok(Self {
            name,
            direction,
            access,
            next,
        })
    }

    /// Waits until a client connects. Call again to wait for the next one.
    ///
    /// # Errors
    ///
    /// Fails if the client vanished while connecting. It is fine to try again.
    pub fn accept(&mut self) -> io::Result<Client> {
        let handle = HANDLE(self.next.as_raw_handle());
        // SAFETY: `handle` stays valid while `self.next` lives; synchronous, no OVERLAPPED.
        let connected = unsafe { ConnectNamedPipe(handle, None) };
        let mut process_id = 0;
        // SAFETY: as above, and the out-pointer is a valid local. On failure the id stays 0.
        let _ = unsafe { GetNamedPipeClientProcessId(handle, &raw mut process_id) };
        // Before letting go of this end, even if its client is gone: a new one takes clients from
        // the moment it exists.
        let no_flags = FILE_FLAGS_AND_ATTRIBUTES::default();
        let next = create(&self.name, self.direction, &self.access, no_flags)?;
        let pipe = mem::replace(&mut self.next, next);
        match connected {
            // The client connected before this call: that is success.
            Err(error) if error.code() != ERROR_PIPE_CONNECTED.to_hresult() => Err(error.into()),
            _ => Ok(Client { pipe, process_id }),
        }
    }
}

/// Creates one more end of the pipe `name`, for one client.
fn create(
    name: &HSTRING,
    direction: Direction,
    access: &Access,
    flags: FILE_FLAGS_AND_ATTRIBUTES,
) -> io::Result<File> {
    let way = match direction {
        Direction::Outbound => PIPE_ACCESS_OUTBOUND,
        Direction::Inbound => PIPE_ACCESS_INBOUND,
    };
    let attributes = access.attributes();
    // SAFETY: the name is NUL-terminated, and the attributes point at a descriptor `access`
    // keeps alive.
    let handle = unsafe {
        CreateNamedPipeW(
            name,
            way | flags,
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
    Ok(unsafe { File::from_raw_handle(handle.0 as RawHandle) })
}

/// Opens the client's end of the pipe `name`, if the program serving it is `server`.
///
/// Every account on the computer sees the same pipe names, and whoever creates one first has
/// it. Without asking who that was, a client would believe anyone.
///
/// # Errors
///
/// Fails if nobody serves the pipe ([`io::ErrorKind::NotFound`]), or if another program does
/// ([`io::ErrorKind::PermissionDenied`]).
pub fn connect(name: &str, direction: Direction, server: &Path) -> io::Result<File> {
    let pipe = OpenOptions::new()
        .read(direction == Direction::Outbound)
        .write(direction == Direction::Inbound)
        // Whoever serves the pipe may know who is calling, but not act in their name.
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(name)?;
    let mut process_id = 0;
    // SAFETY: `pipe` is the client's end of a connected pipe; the out-pointer is a valid local.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &raw mut process_id) }?;
    if !process::runs(process_id, server) {
        let expected = server.file_name().unwrap_or_default().display();
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{name} belongs to a program other than this {expected}"),
        ));
    }
    Ok(pipe)
}

/// Who can open a pipe.
#[derive(Debug)]
struct Access(PSECURITY_DESCRIPTOR);

impl Access {
    /// Only the user running this program, and not from a program Windows runs with less trust
    /// than usual, such as a browser's sandbox. The default would let everyone on the computer
    /// read what goes through.
    fn owner_only() -> io::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: a constant, valid string and a valid out-pointer. The string is a protected
        // list with one entry (the owner, all rights) and a label (from medium integrity up, to
        // write and to read).
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                w!("D:P(A;;GA;;;OW)S:(ML;;NWNR;;;ME)"),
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

impl Drop for Access {
    fn drop(&mut self) {
        // SAFETY: the descriptor came from `owner_only`, whose conversion asks for LocalFree.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::io::{Read, Write};

    use super::*;

    fn name(test: &str) -> String {
        format!(r"\\.\pipe\stapes-test-{}-{test}", std::process::id())
    }

    /// Opens the client's end of a pipe this test serves.
    fn open(name: &str, direction: Direction) -> File {
        connect(name, direction, &env::current_exe().unwrap()).unwrap()
    }

    #[test]
    fn the_same_user_reads_what_the_server_writes_one_client_after_another() {
        let name = name("clients");
        let mut server = PipeServer::new(&name, Direction::Outbound).unwrap();
        for greeting in [b"first", b"again"] {
            let mut client = open(&name, Direction::Outbound);
            let mut accepted = server.accept().unwrap();
            assert_eq!(accepted.process_id, std::process::id());
            accepted.pipe.write_all(greeting).unwrap();
            let mut heard = [0; 5];
            client.read_exact(&mut heard).unwrap();
            assert_eq!(&heard, greeting);
        }
    }

    #[test]
    fn the_server_reads_what_the_client_writes() {
        let name = name("commands");
        let mut server = PipeServer::new(&name, Direction::Inbound).unwrap();
        let mut client = open(&name, Direction::Inbound);
        let mut accepted = server.accept().unwrap().pipe;
        client.write_all(b"hello").unwrap();
        drop(client);
        let mut heard = Vec::new();
        accepted.read_to_end(&mut heard).unwrap();
        assert_eq!(heard, b"hello");
    }

    #[test]
    fn a_client_that_gave_up_does_not_hold_the_next() {
        let name = name("gone");
        let mut server = PipeServer::new(&name, Direction::Outbound).unwrap();
        drop(open(&name, Direction::Outbound));
        assert!(server.accept().is_err());
        let _client = open(&name, Direction::Outbound);
        assert!(server.accept().is_ok());
    }

    #[test]
    fn the_name_stays_taken_from_the_first_client_to_the_last() {
        let name = name("taken");
        let is_taken = || PipeServer::new(&name, Direction::Outbound).is_err();
        let mut server = PipeServer::new(&name, Direction::Outbound).unwrap();
        assert!(is_taken());
        let client = open(&name, Direction::Outbound);
        let accepted = server.accept().unwrap();
        drop((client, accepted));
        assert!(is_taken());
        drop(server);
        assert!(!is_taken());
    }

    #[test]
    fn a_pipe_another_program_serves_is_refused() {
        let name = name("another");
        let _server = PipeServer::new(&name, Direction::Outbound).unwrap();
        let expected = Path::new(r"C:\Windows\explorer.exe");
        let error = connect(&name, Direction::Outbound, expected).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn nobody_serving_is_told_apart() {
        let nobody = &env::current_exe().unwrap();
        let error = connect(&name("nobody"), Direction::Outbound, nobody).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
