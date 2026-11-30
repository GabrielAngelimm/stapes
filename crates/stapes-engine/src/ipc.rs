//! The engine side of the interface link (ADR 0006).
//!
//! Two one-way named pipes: the engine writes [`ToUi`] lines to the events
//! pipe and reads [`ToEngine`] lines from the commands pipe. One interface at
//! a time; a new connection replaces the old one.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;

use stapes_ipc::{COMMANDS_PIPE, EVENTS_PIPE, ToEngine, ToUi};
use stapes_win::pipe::{Direction, accept};

use crate::events::EngineEvent;

/// Where messages to the interface go. Cheap to clone; sending with no
/// interface connected does nothing.
#[derive(Clone, Default)]
pub(crate) struct UiOutbox {
    writer: Arc<Mutex<Option<BufWriter<File>>>>,
}

impl UiOutbox {
    /// Sends one message to the connected interface, if any.
    pub(crate) fn send(&self, message: &ToUi) {
        let Ok(line) = stapes_ipc::encode(message) else {
            return;
        };
        let Ok(mut writer) = self.writer.lock() else {
            return;
        };
        let delivered = writer.as_mut().is_some_and(|w| {
            w.write_all(line.as_bytes())
                .and_then(|()| w.flush())
                .is_ok()
        });
        if !delivered && writer.is_some() {
            tracing::debug!("interface disconnected");
            *writer = None;
        }
    }

    /// Whether an interface is connected right now.
    pub(crate) fn connected(&self) -> bool {
        self.writer.lock().is_ok_and(|w| w.is_some())
    }

    fn replace(&self, file: File) {
        if let Ok(mut writer) = self.writer.lock() {
            *writer = Some(BufWriter::new(file));
        }
    }
}

/// Starts the two pipe servers. Connections and commands arrive as engine events.
pub(crate) fn start(events: &Sender<EngineEvent>) -> UiOutbox {
    let outbox = UiOutbox::default();

    let events_outbox = outbox.clone();
    let connected = events.clone();
    thread::spawn(move || {
        loop {
            match accept(EVENTS_PIPE, Direction::Outbound) {
                Ok(file) => {
                    events_outbox.replace(file);
                    if connected.send(EngineEvent::UiConnected).is_err() {
                        return;
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "events pipe failed; the interface cannot connect");
                    return;
                }
            }
        }
    });

    let commands = events.clone();
    thread::spawn(move || {
        loop {
            let file = match accept(COMMANDS_PIPE, Direction::Inbound) {
                Ok(file) => file,
                Err(error) => {
                    tracing::error!(%error, "commands pipe failed; the interface cannot send commands");
                    return;
                }
            };
            for line in BufReader::new(file).lines() {
                let Ok(line) = line else { break };
                match stapes_ipc::decode::<ToEngine>(&line) {
                    Ok(command) => {
                        if commands.send(EngineEvent::Command(command)).is_err() {
                            return;
                        }
                    }
                    Err(error) => tracing::warn!(%error, "ignoring an unreadable command"),
                }
            }
        }
    });

    outbox
}
