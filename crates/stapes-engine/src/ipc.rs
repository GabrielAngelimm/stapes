//! The engine side of the interface link (ADR 0006).
//!
//! Two one-way named pipes: the engine writes [`ToUi`] lines to the events
//! pipe and reads [`ToEngine`] lines from the commands pipe. One interface at
//! a time; a new connection replaces the old one.

use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;

use stapes_ipc::{COMMANDS_PIPE, EVENTS_PIPE, ToEngine, ToUi};
use stapes_win::pipe::{Direction, accept};

use crate::events::EngineEvent;

/// How many messages may wait for the interface to read them. An interface this far behind
/// is frozen (a healthy one reads in microseconds), and the engine must not wait for it.
const BACKLOG: usize = 256;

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
        let Ok(mut slot) = self.connection.lock() else {
            return;
        };
        let Some(connection) = slot.as_ref() else {
            return;
        };
        let Ok(line) = stapes_ipc::encode(message) else {
            return;
        };
        match connection.lines.try_send(line) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                tracing::warn!("the interface stopped reading; disconnecting it");
                *slot = None;
            }
            Err(TrySendError::Disconnected(_)) => *slot = None,
        }
    }

    /// Whether an interface is connected right now.
    pub(crate) fn connected(&self) -> bool {
        self.connection.lock().is_ok_and(|slot| slot.is_some())
    }

    /// Makes `pipe`, read by process `interface`, the place messages go.
    fn connect(&self, interface: u32, pipe: impl Write + Send + 'static) {
        let (lines, queue) = mpsc::sync_channel(BACKLOG);
        // Only this thread waits for the interface to read, never the engine.
        thread::spawn(move || deliver(&queue, pipe));
        if let Ok(mut slot) = self.connection.lock() {
            *slot = Some(Connection { interface, lines });
        }
    }

    /// Forgets process `interface`, unless another interface took its place already.
    fn disconnect(&self, interface: u32) {
        if let Ok(mut slot) = self.connection.lock()
            && slot.as_ref().is_some_and(|c| c.interface == interface)
        {
            tracing::info!("interface closed");
            *slot = None;
        }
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
    let outbox = UiOutbox::default();
    thread::spawn({
        let outbox = outbox.clone();
        move || serve_events(&outbox)
    });
    thread::spawn({
        let (outbox, events) = (outbox.clone(), events.clone());
        move || serve_commands(&outbox, &events)
    });
    outbox
}

fn serve_events(outbox: &UiOutbox) {
    loop {
        match accept(EVENTS_PIPE, Direction::Outbound) {
            Ok(client) => {
                tracing::info!("interface connected");
                outbox.connect(client.process_id, client.pipe);
            }
            Err(error) => {
                tracing::error!(%error, "events pipe failed; the interface cannot connect");
                return;
            }
        }
    }
}

fn serve_commands(outbox: &UiOutbox, events: &Sender<EngineEvent>) {
    loop {
        let client = match accept(COMMANDS_PIPE, Direction::Inbound) {
            Ok(client) => client,
            Err(error) => {
                tracing::error!(%error, "commands pipe failed; the interface cannot send commands");
                return;
            }
        };
        for line in BufReader::new(client.pipe).lines() {
            let Ok(line) = line else { break };
            match stapes_ipc::decode::<ToEngine>(&line) {
                Ok(command) => {
                    if events.send(EngineEvent::Command(command)).is_err() {
                        return;
                    }
                }
                Err(error) => tracing::warn!(%error, "ignoring an unreadable command"),
            }
        }
        // Reading ends the moment the interface exits. Without this, the engine would only
        // find out by sending to it, and the next click on the tray icon would go nowhere.
        outbox.disconnect(client.process_id);
        // From this thread, so it never overtakes a command of the next interface.
        if events.send(EngineEvent::UiClosed).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::{Duration, Instant};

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
        assert!(!outbox.connected());
    }

    #[test]
    fn an_old_interface_leaving_does_not_disconnect_the_new_one() {
        let outbox = UiOutbox::default();
        outbox.connect(1, io::sink());
        outbox.connect(2, io::sink());
        outbox.disconnect(1);
        assert!(outbox.connected());
        outbox.disconnect(2);
        assert!(!outbox.connected());
    }
}
