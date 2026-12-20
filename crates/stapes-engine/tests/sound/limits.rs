//! What the engine costs, against the limits in `docs/desempenho.md`.

use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::process::Command;
use std::thread;
use std::time::Duration;

use crate::engine::Engine;
use crate::game::Game;
use crate::{Setup, TestResult, until};

/// How long the engine gets to settle in each situation, and for how long it is watched.
const SETTLE_FOR: Duration = Duration::from_secs(4);
const WATCH_FOR: Duration = Duration::from_secs(10);
/// How many times a game opens.
const OPENINGS: usize = 8;

#[test]
#[ignore = "needs an audio output"]
fn the_engine_costs_next_to_nothing() -> TestResult {
    if cfg!(debug_assertions) {
        return Ok(writeln!(io::stdout(), "only a release build has limits")?);
    }
    let setup = Setup::new("cost")?;
    let mut engine = Engine::measuring_for(&setup, 20)?;
    costs_at_most(&engine, "no game open", 0.1, 10.0)?;
    let _game = Game::open_with_tone(&setup, 0.01)?;
    engine.shows_the_game()?;
    costs_at_most(&engine, "measuring a game", 1.0, 15.0)?;
    until("the game is measured", || engine.game()?.loudness_lufs)?;
    costs_at_most(&engine, "protecting a game", 0.2, 10.0)
}

#[test]
#[ignore = "needs an audio output"]
fn the_first_volume_takes_a_moment() -> TestResult {
    let setup = Setup::new("latency")?;
    let mut engine = Engine::start(&setup)?;
    for _ in 0..OPENINGS {
        let game = Game::open(&setup)?;
        engine.shows_the_game()?;
        game.close()?;
        engine.lets_the_game_go()?;
    }
    let log = fs::read_to_string(setup.data().join("logs").join("engine.log"))?;
    // A slow one is also in a warning, with the same number.
    let mut took = log
        .lines()
        .filter(|line| line.contains("game opened audio"))
        .filter_map(|line| line.split_once("latency_ms=")?.1.split(' ').next())
        .map(str::parse)
        .collect::<Result<Vec<f64>, _>>()?;
    took.sort_by(f64::total_cmp);
    writeln!(io::stdout(), "the first volume took, in ms: {took:.2?}")?;
    assert_eq!(took.len(), OPENINGS);
    let usual = took[OPENINGS / 2];
    assert!(usual < 5.0, "{usual} ms");
    Ok(())
}

/// Watches the engine for a while. The limits are a percentage of the whole computer, as in Task
/// Manager, and private memory in MB.
fn costs_at_most(engine: &Engine, doing: &str, cpu: f64, memory: f64) -> TestResult {
    thread::sleep(SETTLE_FOR);
    let before = Usage::of(engine)?;
    thread::sleep(WATCH_FOR);
    let after = Usage::of(engine)?;
    let cores = f64::from(u32::try_from(thread::available_parallelism()?.get())?);
    let used = (after.cpu - before.cpu) / (after.at - before.at) / cores * 100.0;
    let took = after.memory;
    writeln!(io::stdout(), "{doing}: {used:.2}% CPU, {took:.1} MB")?;
    assert!(used < cpu, "{doing} takes {used}% of the CPU");
    assert!(took < memory, "{doing} takes {took} MB");
    Ok(())
}

/// What the engine has used so far.
struct Usage {
    /// Processor time, in the unit of `at`.
    cpu: f64,
    /// Private memory, in MB.
    memory: f64,
    /// When it was read.
    at: f64,
}

impl Usage {
    fn of(engine: &Engine) -> Result<Self, Box<dyn Error>> {
        let ask = format!(
            "$engine = Get-Process -Id {}
             $engine.TotalProcessorTime.Ticks; [DateTime]::UtcNow.Ticks
             $engine.PrivateMemorySize64",
            engine.id()
        );
        let answer = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ask])
            .output()?;
        let answer = String::from_utf8(answer.stdout)?;
        let numbers = answer
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<Vec<f64>, _>>()?;
        let [cpu, at, memory] = numbers[..] else {
            return Err(format!("no numbers in {answer:?}").into());
        };
        Ok(Self {
            cpu,
            memory: memory / 1024.0 / 1024.0,
            at,
        })
    }
}
