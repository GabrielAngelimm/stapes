//! The engine, with an interface connected to it.

use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

use stapes_ipc::{
    GameKey, PROTOCOL_VERSION, SessionView, ToEngine, ToUi, commands_pipe, events_pipe,
};
use stapes_win::pipe::{self, Direction};
use stapes_win::session_id;

use crate::{Setup, TestResult, until};

/// An engine that takes the game of the test for one. Dropping it kills it, as a crash would.
pub(crate) struct Engine {
    process: Child,
    commands: File,
    messages: Receiver<ToUi>,
    sessions: Vec<SessionView>,
}

impl Engine {
    /// Starts an engine that does not take long to measure a game.
    pub(crate) fn start(setup: &Setup) -> Result<Self, Box<dyn Error>> {
        Self::measuring_for(setup, 2)
    }

    /// Starts an engine that measures a game for this many seconds.
    pub(crate) fn measuring_for(setup: &Setup, seconds: u32) -> Result<Self, Box<dyn Error>> {
        let program = Path::new(env!("CARGO_BIN_EXE_stapes-engine"));
        let process = Command::new(program)
            .arg("--manage")
            .arg(setup.game())
            .arg("--data-dir")
            .arg(setup.data())
            .args(["--no-steam", "--no-tray"])
            .args(["--measure-seconds", &seconds.to_string()])
            // In case the test is gone before it.
            .args(["--run-for", "120"])
            .stdout(Stdio::null())
            .spawn()?;
        let events = until("the engine answers", || {
            match pipe::connect(&events_pipe(session_id()), Direction::Outbound, program) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                answer => Some(answer),
            }
        })??;
        let (heard, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(events).lines().map_while(Result::ok) {
                if let Ok(message) = stapes_ipc::decode(&line) {
                    let _ = heard.send(message);
                }
            }
        });
        let mut engine = Self {
            process,
            commands: pipe::connect(&commands_pipe(session_id()), Direction::Inbound, program)?,
            messages,
            sessions: Vec::new(),
        };
        engine.send(&ToEngine::Hello {
            protocol: PROTOCOL_VERSION,
        })?;
        Ok(engine)
    }

    pub(crate) fn id(&self) -> u32 {
        self.process.id()
    }

    pub(crate) fn send(&mut self, command: &ToEngine) -> TestResult {
        let line = stapes_ipc::encode(command)?;
        Ok(self.commands.write_all(line.as_bytes())?)
    }

    /// The game, as the panel shows it now.
    pub(crate) fn game(&mut self) -> Option<&SessionView> {
        for message in self.messages.try_iter() {
            if let ToUi::Snapshot(snapshot) = message {
                self.sessions = snapshot.sessions;
            }
        }
        self.sessions.first()
    }

    /// Waits for the game to show in the panel.
    pub(crate) fn shows_the_game(&mut self) -> Result<GameKey, String> {
        until("the game shows in the panel", || {
            Some(self.game()?.game.clone())
        })
    }

    /// Waits for the game to leave the panel.
    pub(crate) fn lets_the_game_go(&mut self) -> Result<(), String> {
        until("the game leaves the panel", || {
            self.game().is_none().then_some(())
        })
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
