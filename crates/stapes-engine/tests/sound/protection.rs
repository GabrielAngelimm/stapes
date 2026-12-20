//! The engine and a game, from its first sound until it closes.

use std::time::{Duration, Instant};

use stapes_core::{Decibels, Volume};
use stapes_ipc::{SessionState, ToEngine};

use crate::engine::Engine;
use crate::game::Game;
use crate::{Setup, TestResult, until};

/// What a game never measured gets.
const SHIELD: Decibels = Decibels::new(-12.0);

/// Behind the shield, for a game that would play at `volume`.
fn shielded(volume: f32) -> Volume {
    Volume::new(volume).with_gain(SHIELD)
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_never_opened_is_behind_the_shield_before_its_first_sound() -> TestResult {
    let setup = Setup::new("first-sound")?;
    let mut engine = Engine::start(&setup)?;
    let game = Game::open(&setup)?;
    let first = game.first_volume;
    assert!(first.is_same_as(shielded(1.0)), "it started at {first}");
    engine.shows_the_game()?;
    let state = engine.game().map(|game| game.state);
    assert!(
        matches!(state, Some(SessionState::Measuring { .. })),
        "{state:?}"
    );
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_that_gives_itself_a_volume_as_it_opens_is_behind_the_shield_before_its_first_sound()
-> TestResult {
    let setup = Setup::new("own-start")?;
    let _engine = Engine::start(&setup)?;
    let game = Game::open_with_tone(&setup, 0.5)?;
    let first = game.first_volume;
    assert!(first.is_same_as(shielded(0.5)), "it started at {first}");
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_that_gives_itself_a_volume_goes_back_behind_the_shield() -> TestResult {
    let setup = Setup::new("own-way")?;
    let _engine = Engine::start(&setup)?;
    let mut game = Game::open(&setup)?;
    for volume in [0.5, 1.0] {
        game.set_its_volume(volume)?;
        game.settles_at(shielded(volume))?;
    }
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_is_measured_and_goes_to_the_volume_the_player_chose() -> TestResult {
    let setup = Setup::new("measured")?;
    let mut engine = Engine::start(&setup)?;
    let lufs = -34.0;
    engine.send(&ToEngine::SetReference { lufs })?;
    let game = Game::open_with_tone(&setup, 0.01)?;
    let loudness = until("the game is measured", || engine.game()?.loudness_lufs)?;
    assert!((loudness - -30.0).abs() < 0.5, "measured at {loudness}");
    game.settles_at(Volume::new(0.01).with_gain(Decibels::new(lufs - loudness)))
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_that_closes_gets_its_volume_back() -> TestResult {
    let setup = Setup::new("given-back")?;
    let mut engine = Engine::start(&setup)?;
    let mut game = Game::open(&setup)?;
    game.set_its_volume(0.5)?;
    game.settles_at(shielded(0.5))?;
    engine.shows_the_game()?;
    game.close()?;
    engine.lets_the_game_go()?;
    drop(engine);

    // As if Stapes had never been there.
    let first = Game::open(&setup)?.first_volume;
    assert!(first.is_same_as(Volume::new(0.5)), "it opened at {first}");
    Ok(())
}

#[test]
#[ignore = "needs an audio output"]
fn what_is_not_a_game_glides_back_to_its_volume_until_it_is_one_again() -> TestResult {
    let setup = Setup::new("not-a-game")?;
    let mut engine = Engine::start(&setup)?;
    let program = Game::open(&setup)?;
    let game = engine.shows_the_game()?;
    engine.send(&ToEngine::NotAGame { game: game.clone() })?;
    engine.lets_the_game_go()?;
    let mut last = program.session.volume()?.get();
    let started = Instant::now();
    while last < 1.0 {
        let now = program.session.volume()?.get();
        assert!((0.0..0.1).contains(&(now - last)), "from {last} to {now}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "still at {now}"
        );
        last = now;
    }
    engine.send(&ToEngine::IsAGame { game })?;
    program.settles_at(shielded(1.0))
}

#[test]
#[ignore = "needs an audio output"]
fn a_game_is_not_turned_down_twice_after_the_engine_dies() -> TestResult {
    let setup = Setup::new("killed")?;
    let engine = Engine::start(&setup)?;
    let game = Game::open(&setup)?;
    game.settles_at(shielded(1.0))?;
    drop(engine);
    game.close()?;

    let _engine = Engine::start(&setup)?;
    Game::open(&setup)?.settles_at(shielded(1.0))
}
