//! The fake game of `stapes-audio-win`, seen from outside.

use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use stapes_audio_win::{AudioSession, Com, SessionWatcher};
use stapes_core::Volume;

use crate::{PATIENCE, Setup, TestResult, until};

/// A game that is playing. It closes by itself when this is dropped.
pub(crate) struct Game {
    /// Its session in the mixer.
    pub(crate) session: AudioSession,
    /// Where its slider was when it started to play.
    pub(crate) first_volume: Volume,
    volumes: ChildStdin,
    process: Child,
    _com: Com,
}

impl Game {
    /// Opens the game, playing silence.
    pub(crate) fn open(setup: &Setup) -> Result<Self, Box<dyn Error>> {
        Self::run(&mut Command::new(setup.game()))
    }

    /// Opens the game, which gives itself this volume and then plays a tone.
    pub(crate) fn open_with_tone(setup: &Setup, volume: f32) -> Result<Self, Box<dyn Error>> {
        Self::run(Command::new(setup.game()).arg(volume.to_string()))
    }

    fn run(game: &mut Command) -> Result<Self, Box<dyn Error>> {
        let com = Com::init_mta()?;
        let (opened, sessions) = mpsc::channel();
        let watcher = SessionWatcher::start(move |session, _| {
            let _ = opened.send(session);
        })?;
        if watcher.device_count() == 0 {
            return Err("this computer has no audio output".into());
        }
        let mut process = game.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (Some(volumes), Some(said)) = (process.stdin.take(), process.stdout.take()) else {
            return Err("the game cannot be talked to".into());
        };
        let session = loop {
            let session = sessions.recv_timeout(PATIENCE)??;
            if session.process_id() == process.id() {
                break session;
            }
        };
        let mut first_volume = String::new();
        BufReader::new(said).read_line(&mut first_volume)?;
        Ok(Self {
            session,
            first_volume: Volume::new(first_volume.trim().parse()?),
            volumes,
            process,
            _com: com,
        })
    }

    /// The game gives itself a volume.
    pub(crate) fn set_its_volume(&mut self, volume: f32) -> TestResult {
        Ok(writeln!(self.volumes, "{volume}")?)
    }

    /// Waits for its slider to get somewhere, and checks that it stays there.
    pub(crate) fn settles_at(&self, volume: Volume) -> TestResult {
        let is_there = || Ok::<_, Box<dyn Error>>(self.session.volume()?.is_same_as(volume));
        until(&format!("the slider at {volume}"), || {
            is_there().unwrap_or(false).then_some(())
        })?;
        thread::sleep(Duration::from_millis(300));
        assert!(is_there()?, "it left for {}", self.session.volume()?);
        Ok(())
    }

    /// Closes the game, and waits until it did.
    pub(crate) fn close(mut self) -> TestResult {
        drop(self.volumes);
        // Windows only keeps a new volume for a closed session once nobody holds it.
        drop(self.session);
        self.process.wait()?;
        Ok(())
    }
}
