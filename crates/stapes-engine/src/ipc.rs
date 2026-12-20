//! The engine side of the interface link (ADR 0006).
//!
//! Two one-way named pipes: the engine writes [`ToUi`] lines to the events
//! pipe and reads [`ToEngine`] lines from the commands pipe. One interface at
//! a time; a new connection replaces the old one.
//!
//! The engine speaks first. An interface that asked for something before its
//! connection was in place would get no answer, so it waits for the greeting.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use stapes_ipc::{PROTOCOL_VERSION, ToEngine, ToUi, commands_pipe, events_pipe};
use stapes_win::pipe::{Client, Direction, PipeServer};

use crate::events::EngineEvent;

/// How many messages may wait for the interface to read them. An interface this far behind
/// is frozen (a healthy one reads in microseconds), and the engine must not wait for it.
const BACKLOG: usize = 256;

/// The longest a command may be. The longest there is takes less than 200 bytes.
const LONGEST_COMMAND: u64 = 4096;

/// How long to wait before trying again when a pipe fails.
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// The interface that is listening.
struct Connection {
    /// Its process.
    interface: u32,
    lines: SyncSender<String>,
}

/// Where messages to the interface go. Cheap to clone; sending with no
/// interface connected does nothing, and sending never blocks.
#[derive(Clone, Default)]
pub(crate) struct UiOutbox {
    connection: Arc<Mutex<Option<Connection>>>,
}

impl UiOutbox {
    /// Sends one message to the connected interface, if any.
    pub(crate) fn send(&self, message: &ToUi) {
        let mut connection = self.connection();
        let Some(interface) = connection.as_ref() else {
            return;
        };
        let line = match stapes_ipc::encode(message) {
            Ok(line) => line,
            Err(error) => {
                tracing::error!(%error, "could not write a message to the interface");
                return;
            }
        };
        match interface.lines.try_send(line) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                tracing::warn!("the interface stopped reading; disconnecting it");
                *connection = None;
            }
            Err(TrySendError::Disconnected(_)) => *connection = None,
        }
    }

    /// Whether an interface is connected right now.
    pub(crate) fn is_connected(&self) -> bool {
        self.connection().is_some()
    }

    /// Makes `pipe`, read by process `interface`, the place messages go, and greets it.
    pub(crate) fn connect(&self, interface: u32, pipe: impl Write + Send + 'static) {
        let (lines, queue) = mpsc::sync_channel(BACKLOG);
        // Only this thread waits for the interface to read, never the engine.
        thread::spawn(move || deliver(&queue, pipe));
        *self.connection() = Some(Connection { interface, lines });
        self.greet();
    }

    /// Says which Stapes this is. The answer to a greeting always finds the connection in place.
    pub(crate) fn greet(&self) {
        self.send(&ToUi::Hello {
            protocol: PROTOCOL_VERSION,
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        });
    }

    /// Forgets process `interface`, unless another interface took its place already.
    fn disconnect(&self, interface: u32) {
        let mut connection = self.connection();
        if connection
            .as_ref()
            .is_some_and(|c| c.interface == interface)
        {
            tracing::info!("interface closed");
            *connection = None;
        }
    }

    fn connection(&self) -> MutexGuard<'_, Option<Connection>> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Writes queued lines until the queue closes or the interface goes away.
fn deliver(queue: &Receiver<String>, mut pipe: impl Write) {
    while let Ok(line) = queue.recv() {
        if pipe.write_all(line.as_bytes()).is_err() {
            return;
        }
    }
}

/// Starts the two pipe servers. Commands arrive as engine events.
pub(crate) fn start(events: &Sender<EngineEvent>) -> UiOutbox {
    let session = stapes_win::session_id();
    let outbox = UiOutbox::default();
    thread::spawn({
        let outbox = outbox.clone();
        move || {
            serve(&events_pipe(session), Direction::Outbound, |client| {
                tracing::info!("interface connected");
                outbox.connect(client.process_id, client.pipe);
            });
        }
    });
    thread::spawn({
        let (outbox, events) = (outbox.clone(), events.clone());
        move || {
            serve(&commands_pipe(session), Direction::Inbound, |client| {
                read_commands(client.pipe, |command| {
                    let _ = events.send(EngineEvent::Command(command));
                });
                // Reading ends the moment the interface exits. Without this, the engine would
                // only find out by sending to it, and the next click on the tray icon would go
                // nowhere.
                outbox.disconnect(client.process_id);
                // From this thread, so it never overtakes a command of the next interface.
                let _ = events.send(EngineEvent::UiClosed);
            });
        }
    });
    outbox
}

/// Meets one client of a pipe after another, for as long as the engine runs.
fn serve(name: &str, direction: Direction, mut on_client: impl FnMut(Client)) {
    let mut server = create(name, direction);
    loop {
        match server.accept() {
            Ok(client) => on_client(client),
            Err(error) => {
                tracing::warn!(name, %error, "the interface could not connect");
                thread::sleep(RETRY_AFTER);
            }
        }
    }
}

/// Creates a pipe, waiting for its name if another program has it.
fn create(name: &str, direction: Direction) -> PipeServer {
    let mut warned = false;
    loop {
        match PipeServer::new(name, direction) {
            Ok(server) => return server,
            Err(error) if !warned => {
                tracing::warn!(name, %error, "the interface cannot connect yet; trying again");
                warned = true;
            }
            Err(_) => {}
        }
        thread::sleep(RETRY_AFTER);
    }
}

/// Reads commands, one per line, until the pipe closes or stops making sense.
fn read_commands(pipe: impl Read, mut on_command: impl FnMut(ToEngine)) {
    let mut pipe = BufReader::new(pipe);
    let mut line = String::new();
    loop {
        line.clear();
        let read = pipe.by_ref().take(LONGEST_COMMAND).read_line(&mut line);
        if line.is_empty() {
            return;
        }
        if read.is_err() || !line.ends_with('\n') {
            tracing::warn!("the interface does not speak in commands; disconnecting it");
            return;
        }
        match stapes_ipc::decode(&line) {
            Ok(command) => on_command(command),
            Err(error) => tracing::warn!(%error, "ignoring an unreadable command"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Instant;

    use super::*;

    /// A pipe nobody reads: every write waits until the test ends.
    struct Frozen(Receiver<()>);

    impl Write for Frozen {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            let _ = self.0.recv();
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_frozen_interface_never_holds_the_engine() {
        let outbox = UiOutbox::default();
        let (_unfreeze, frozen) = mpsc::channel();
        outbox.connect(1, Frozen(frozen));
        let started = Instant::now();
        for _ in 0..BACKLOG * 2 {
            outbox.send(&ToUi::ShowPanel);
        }
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!outbox.is_connected());
    }

    #[test]
    fn an_old_interface_leaving_does_not_disconnect_the_new_one() {
        let outbox = UiOutbox::default();
        outbox.connect(1, io::sink());
        outbox.connect(2, io::sink());
        outbox.disconnect(1);
        assert!(outbox.is_connected());
        outbox.disconnect(2);
        assert!(!outbox.is_connected());
    }

    #[test]
    fn whoever_connects_is_greeted() {
        let outbox = UiOutbox::default();
        let (mut interface, engine) = io::pipe().unwrap();
        outbox.connect(1, engine);
        outbox.disconnect(1);
        let mut heard = String::new();
        interface.read_to_string(&mut heard).unwrap();
        let greeting = stapes_ipc::decode(&heard).unwrap();
        assert!(matches!(greeting, ToUi::Hello { protocol, .. } if protocol == PROTOCOL_VERSION));
    }

    fn commands_in(sent: &[u8]) -> Vec<ToEngine> {
        let mut commands = Vec::new();
        read_commands(sent, |command| commands.push(command));
        commands
    }

    #[test]
    fn a_line_that_is_not_a_command_is_skipped() {
        let sent = "{\"type\":\"dance\"}\n{\"type\":\"watchMeters\",\"enabled\":true}\n";
        assert_eq!(
            commands_in(sent.as_bytes()),
            [ToEngine::WatchMeters { enabled: true }]
        );
    }

    #[test]
    fn whoever_does_not_speak_in_lines_is_not_listened_to() {
        let endless = "x".repeat(64 * 1024);
        let valid = "{\"type\":\"watchMeters\",\"enabled\":true}\n";
        assert_eq!(commands_in(format!("{endless}\n{valid}").as_bytes()), []);
        assert_eq!(commands_in(b"\xff\xfe\n"), []);
    }
}
