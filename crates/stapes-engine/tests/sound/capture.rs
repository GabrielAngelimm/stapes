//! What a capture hears, which measuring a game depends on.

use std::error::Error;
use std::process;
use std::time::{Duration, Instant};

use stapes_audio_win::{CAPTURE_SAMPLE_RATE, Packet, ProcessCapture, SessionWatcher};
use stapes_core::Volume;

use crate::game::Game;
use crate::{Setup, TestResult};

/// How long a volume plays before it is listened to, and for how long it is.
const SETTLE_FOR: Duration = Duration::from_millis(600);
const LISTEN_FOR: Duration = Duration::from_millis(600);

#[test]
#[ignore = "needs an audio output"]
fn a_game_is_heard_after_its_volume_in_the_mixer() -> TestResult {
    let setup = Setup::new("mixer")?;
    let game = Game::open_with_tone(&setup, 0.01)?;
    let capture = ProcessCapture::start(game.session.process_id())?;
    let whole = peak_heard(&capture)?;
    assert!(whole > 0.0, "nothing was heard");
    for part in [0.5, 0.25] {
        game.session.set_volume(Volume::new(0.01 * part))?;
        let heard = peak_heard(&capture)? / whole;
        assert!((heard / part - 1.0).abs() < 0.05, "{heard} of it at {part}");
    }
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn nothing_the_game_plays_is_lost() -> TestResult {
    let setup = Setup::new("every-bit")?;
    let game = Game::open_with_tone(&setup, 0.01)?;
    let capture = ProcessCapture::start(game.session.process_id())?;
    let started = Instant::now();
    let mut frames = 0;
    while started.elapsed() < LISTEN_FOR * 3 {
        capture.wait(LISTEN_FOR);
        capture.drain(|packet| {
            frames += match packet {
                Packet::Samples(samples) => samples.len() / 2,
                Packet::Silence(silent) => silent,
            };
        })?;
    }
    let played = started.elapsed().as_secs_f64() * f64::from(CAPTURE_SAMPLE_RATE);
    let heard = f64::from(u32::try_from(frames)?) / played;
    assert!(heard > 0.95, "{heard} of it was heard");
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn turning_stapes_down_in_the_mixer_does_not_change_what_it_hears() -> TestResult {
    let setup = Setup::new("own-volume")?;
    let game = Game::open_with_tone(&setup, 0.01)?;
    let first = ProcessCapture::start(game.session.process_id())?;
    let whole = peak_heard(&first)?;
    assert!(whole > 0.0, "nothing was heard");
    // Some versions of Windows allow one capture of the game at a time.
    drop(first);
    let mut turned_down = 0;
    for session in SessionWatcher::start(|_, _| {})?.existing_sessions() {
        let session = session?;
        if session.process_id() == process::id() {
            session.set_volume(Volume::new(0.1))?;
            turned_down += 1;
        }
    }
    assert!(turned_down > 0, "Stapes is not in the mixer");
    let second = ProcessCapture::start(game.session.process_id())?;
    let heard = peak_heard(&second)? / whole;
    assert!((heard - 1.0).abs() < 0.05, "{heard} of it");
    Ok(())
}

/// The highest sample the capture hears once what played before is gone.
fn peak_heard(capture: &ProcessCapture) -> Result<f32, Box<dyn Error>> {
    let started = Instant::now();
    let mut peak = 0.0_f32;
    while started.elapsed() < SETTLE_FOR + LISTEN_FOR {
        capture.drain(|packet| {
            if let Packet::Samples(samples) = packet
                && started.elapsed() > SETTLE_FOR
            {
                peak = samples.iter().fold(peak, |peak, s| peak.max(s.abs()));
            }
        })?;
        capture.wait(LISTEN_FOR);
    }
    Ok(peak)
}
