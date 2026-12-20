//! What only shows with a real output: the Windows mixer, a program that plays in it and the
//! engine in between.
//!
//! ```text
//! cargo build --release -p stapes-audio-win --example fake_game
//! cargo test --release -p stapes-engine --test sound -- --ignored
//! ```
//!
//! Stapes has to be closed: each Windows session has one engine. Nobody hears the tests. The
//! game plays silence, or a 60 Hz tone more than 60 dB below full scale.

mod capture;
mod engine;
mod game;
mod limits;
mod protection;

use std::error::Error;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

type TestResult = Result<(), Box<dyn Error>>;

/// The longest anything here may take.
const PATIENCE: Duration = Duration::from_secs(15);

/// Held by the test that is running: they all share the mixer.
static TURN: Mutex<()> = Mutex::new(());

/// What a test starts with: a game Windows never saw, and nothing Stapes remembers.
struct Setup {
    folder: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl Setup {
    fn new(test: &str) -> Result<Self, Box<dyn Error>> {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = env::temp_dir().join(format!("stapes-{test}-{}", process::id()));
        fs::create_dir_all(&folder)?;
        let setup = Self {
            folder,
            _turn: turn,
        };
        // Windows keeps a volume for each program, by its path.
        let fake_game = env::current_exe()?.with_file_name("../examples/fake_game.exe");
        fs::copy(&fake_game, setup.game())
            .map_err(|error| format!("no {}: {error}", fake_game.display()))?;
        Ok(setup)
    }

    /// The game's executable.
    fn game(&self) -> PathBuf {
        let name = self.folder.file_name().unwrap_or_default();
        self.folder.join(name).with_extension("exe")
    }

    /// Where the engine keeps its data.
    fn data(&self) -> PathBuf {
        self.folder.join("data")
    }
}

impl Drop for Setup {
    // Shown only when the test fails, and then the engine's log tells why.
    #[allow(clippy::print_stdout)]
    fn drop(&mut self) {
        if let Ok(log) = fs::read_to_string(self.data().join("logs").join("engine.log")) {
            println!("--- the engine's log\n{log}");
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// Waits for something to happen, and fails if it never does.
fn until<T>(what: &str, mut happened: impl FnMut() -> Option<T>) -> Result<T, String> {
    let started = Instant::now();
    loop {
        if let Some(value) = happened() {
            return Ok(value);
        }
        if started.elapsed() > PATIENCE {
            return Err(format!("it did not happen: {what}"));
        }
        thread::sleep(Duration::from_millis(10));
    }
}
