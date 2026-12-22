//! The whole engine, with games that only pretend to play.

mod by_chance;

use std::cell::Cell;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;

use stapes_audio_win::ChangedBy;
use stapes_core::{
    Decibels, ExecutableName, GainPolicy, Lufs, Reading, SteamAppId, Timing, Volume,
};
use stapes_ipc::{GameKey, PROTOCOL_VERSION, SessionState, Snapshot, ToEngine};
use stapes_steam::{AppManifest, Catalog, InstalledGame};
use stapes_store::Store;

use super::*;
use crate::audio::fake::FakeAudio;
use crate::fast_path::FastPath;
use crate::knowledge::{Knowledge, SharedKnowledge};
use crate::outputs::Watched;

/// The longest anything takes to happen.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long a game takes to glide to its volume.
const GLIDES_FOR: Duration = Duration::from_millis(200);

/// A game the engine is told to manage.
const GAME: &str = r"C:\Games\Game.exe";
/// A game of the Steam library, and the launcher that comes with it.
const STEAM_GAME: &str = r"C:\Steam\steamapps\common\Hades\Hades.exe";
const STEAM_LAUNCHER: &str = r"C:\Steam\steamapps\common\Hades\launcher.exe";

const HALF: Decibels = Decibels::new(-6.0206);

fn game() -> GameId {
    GameId::Executable(ExecutableName::from_path(GAME).unwrap())
}

fn steam_game() -> GameId {
    GameId::Steam(SteamAppId::new(1_145_360))
}

fn key(game: &GameId) -> GameKey {
    GameKey(game.to_string())
}

fn catalog() -> Catalog {
    let manifest = AppManifest {
        app_id: SteamAppId::new(1_145_360),
        name: "Hades".into(),
        install_dir: "Hades".into(),
        size_on_disk: 1,
    };
    Catalog::new(InstalledGame::new(Path::new(r"C:\Steam"), manifest))
}

/// The interface's end of the pipe.
struct Interface(Sender<ToUi>);

impl Write for Interface {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        let message = stapes_ipc::decode(str::from_utf8(line).unwrap()).unwrap();
        let _ = self.0.send(message);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// An engine with an interface connected, driven by the test.
struct Engine {
    orchestrator: Orchestrator,
    fast_path: FastPath,
    events: Receiver<EngineEvent>,
    interface: Receiver<ToUi>,
    /// How many times the outputs were looked at.
    rescans: Rc<Cell<u32>>,
}

impl Engine {
    fn start() -> Self {
        Self::remembering(|_| {})
    }

    /// An engine that starts with what `remember` writes in its database.
    fn remembering(remember: impl FnOnce(&Store)) -> Self {
        Self::with(GLIDES_FOR, remember)
    }

    /// Likewise, with games that take `ramp_for` to glide to their volume.
    fn with(ramp_for: Duration, remember: impl FnOnce(&Store)) -> Self {
        let store = Store::open_in_memory().unwrap();
        remember(&store);
        let timing = Timing {
            measure_for: Duration::from_secs(2),
            ramp_for,
        };
        let managed = vec![ExecutableName::from_path(GAME).unwrap()];
        let knowledge = Knowledge::load(&store, catalog(), managed, timing).unwrap();
        let knowledge = SharedKnowledge::new(knowledge);
        let (events, received) = mpsc::channel();
        let rescans = Rc::new(Cell::new(0));
        let outputs = Outputs::new({
            let rescans = Rc::clone(&rescans);
            move || {
                rescans.set(rescans.get() + 1);
                Ok(Watched::new((), 1, Vec::new()))
            }
        });
        let ui = UiOutbox::default();
        let (to_interface, interface) = mpsc::channel();
        ui.connect(1, Interface(to_interface));
        let greeting = interface.recv_timeout(PATIENCE);
        assert!(matches!(greeting, Ok(ToUi::Hello { .. })));
        let fast_path = FastPath::new(knowledge.clone(), events.clone(), None);
        let orchestrator = Orchestrator::new(Parts {
            records: Records { store, knowledge },
            outputs,
            catalog_reader: CatalogReader::new(None, events.clone()),
            artwork: Artwork::new(PathBuf::new()),
            interface: Launcher::new(Path::new("")),
            ui,
            tray: None,
            events,
            is_development: true,
        });
        Self {
            orchestrator,
            fast_path,
            events: received,
            interface,
            rescans,
        }
    }

    /// A program opens audio, with its slider at `volume`.
    fn opens(&self, executable: &str, id: &str, volume: f32) -> Arc<FakeAudio> {
        let audio = FakeAudio::new(id, volume);
        self.reports(executable, &audio);
        audio
    }

    /// Windows reports a session.
    fn reports(&self, executable: &str, audio: &Arc<FakeAudio>) {
        self.fast_path
            .on_program(audio.clone(), executable, Instant::now(), false);
    }

    /// Goes on until `happened`.
    fn until(&mut self, mut happened: impl FnMut(&mut Self) -> bool) {
        let give_up_at = Instant::now() + PATIENCE;
        while !happened(self) {
            assert!(Instant::now() < give_up_at, "it never happened");
            match self.events.recv_timeout(Duration::from_millis(5)) {
                Ok(event) => assert!(self.orchestrator.on_event(event)),
                Err(RecvTimeoutError::Timeout) => {}
                Err(error) => panic!("{error}"),
            }
            self.orchestrator.advance();
        }
    }

    /// Goes on for this long.
    fn go_on_for(&mut self, time: Duration) {
        let until = Instant::now() + time;
        self.until(|_| Instant::now() >= until);
    }

    /// Deals with everything that is waiting.
    fn catch_up(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            assert!(self.orchestrator.on_event(event));
        }
        self.orchestrator.advance();
    }

    fn command(&mut self, command: ToEngine) {
        self.catch_up();
        self.orchestrator.on_command(command);
    }

    /// What a window that opens now shows.
    fn next_snapshot(&mut self) -> Snapshot {
        // Messages arrive in order, from another thread. Whatever was still on its way is older
        // than the answer to this hello.
        self.orchestrator.on_command(ToEngine::Hello {
            protocol: PROTOCOL_VERSION,
        });
        while !matches!(self.next_message(), ToUi::Hello { .. }) {}
        loop {
            if let ToUi::Snapshot(snapshot) = self.next_message() {
                return snapshot;
            }
        }
    }

    fn next_message(&self) -> ToUi {
        self.interface.recv_timeout(PATIENCE).unwrap()
    }

    /// The player's volume and what Stapes set under it, as the database has them.
    fn journal(&self, volume: &str) -> (f32, f32) {
        let journal = self.orchestrator.records.store.journal().unwrap();
        let entry = journal.iter().find(|entry| entry.volume == volume).unwrap();
        (entry.original.get(), entry.applied.unwrap().get())
    }

    /// How loud a game is, if that was the last word about it.
    fn loudness(&self, game: &GameId) -> Option<f32> {
        let knowledge = self.orchestrator.records.knowledge.lock();
        knowledge.loudness(game).map(Lufs::get)
    }

    /// How loud the open games were heard to be so far, the first one to open first.
    fn heard(&self) -> Vec<Option<f32>> {
        let mut open: Vec<_> = self.orchestrator.open.values().collect();
        open.sort_by_key(|open| open.session.id());
        open.iter()
            .map(|open| open.session.reading().map(|known| known.loudness.get()))
            .collect()
    }
}

/// As loud as it takes for Stapes to play the game at half its volume.
fn twice_too_loud(store: &Store) {
    let reference = GainPolicy::default().reference().get();
    let loudness = Lufs::new(reference.get() - HALF.get());
    store.save_reading(&game(), loudness).unwrap();
}

fn is_at(audio: &FakeAudio, volume: f32) -> bool {
    Volume::new(audio.slider()).is_same_as(Volume::new(volume))
}

fn under(volume: f32, gain: Decibels) -> f32 {
    Volume::new(volume).with_gain(gain).get()
}

/// Where a game at full volume plays until it is measured.
fn shield() -> f32 {
    under(1.0, GainPolicy::DEFAULT_BLIND_SHIELD)
}

#[test]
fn a_game_never_heard_is_protected_measured_and_remembered() {
    let mut engine = Engine::start();
    let audio = engine.opens(GAME, "game", 0.8);
    assert!(
        is_at(&audio, 0.8 * shield()),
        "opened at {}",
        audio.slider()
    );

    // 10 dB above the player's volume.
    audio.play(-10.0);
    engine.until(|engine| engine.loudness(&game()).is_some());
    let loudness = engine.loudness(&game()).unwrap();
    assert!((loudness - -10.0).abs() < 0.3, "{loudness}");

    let target = under(0.8, Decibels::new(-20.0 - loudness));
    engine.until(|_| is_at(&audio, target));
    let (own, applied) = engine.journal("game");
    assert!((own - 0.8).abs() < 1e-3 && (applied - target).abs() < 1e-3);
    assert!(engine.orchestrator.measurements.is_empty());
}

#[test]
fn turning_a_game_down_while_it_is_measured_does_not_make_it_seem_louder() {
    let mut engine = Engine::start();
    let audio = engine.opens(GAME, "game", 1.0);
    audio.play(-20.0);
    engine.until(|engine| {
        let mut measured = engine.orchestrator.measurements.values();
        measured.any(|listening| listening.heard > Duration::ZERO)
    });
    audio.moved(ChangedBy::Mixer, 0.01);
    engine.until(|engine| engine.loudness(&game()).is_some());
    let loudness = engine.loudness(&game()).unwrap();
    assert!((loudness - -20.0).abs() < 1.0, "{loudness}");
}

#[test]
fn a_game_that_was_measured_opens_at_its_volume() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    assert!(is_at(&audio, 0.5));
    engine.catch_up();
    assert!(engine.orchestrator.measurements.is_empty());
    let snapshot = engine.next_snapshot();
    assert_eq!(snapshot.sessions[0].state, SessionState::Protecting);
}

#[test]
fn a_game_that_closes_gets_its_volume_back() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 0.6);
    engine.catch_up();
    audio.close(true);
    engine.until(|engine| engine.orchestrator.open.is_empty());
    assert!(is_at(&audio, 0.6));
    assert_eq!(engine.rescans.get(), 1);
    assert_eq!(engine.next_snapshot().recent[0].game, key(&game()));

    // Windows may not keep the volume that was given back.
    let again = engine.opens(GAME, "game", 0.3);
    assert!(is_at(&again, 0.3));
    engine.catch_up();
    assert!((engine.journal("game").0 - 0.6).abs() < 1e-3);
}

#[test]
fn a_game_that_opens_the_same_session_again_is_taken_over() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.catch_up();
    audio.close(false);
    // It is reported before anyone saw that the old one closed.
    let again = engine.opens(GAME, "game", 1.0);
    assert!(is_at(&again, 1.0));
    engine.until(|engine| engine.rescans.get() == 2);
    engine.reports(GAME, &again);
    assert!(is_at(&again, 0.5));
}

#[test]
fn turning_the_protection_off_and_on_glides_both_ways() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    let game = key(&game());
    engine.command(ToEngine::Ignore { game: game.clone() });
    assert!(audio.slider() < 0.6, "it jumped to {}", audio.slider());
    engine.until(|_| is_at(&audio, 1.0));
    assert_eq!(
        engine.next_snapshot().sessions[0].state,
        SessionState::Ignored
    );

    engine.command(ToEngine::Protect { game });
    engine.until(|_| is_at(&audio, 0.5));
}

#[test]
fn what_is_not_a_game_is_let_go_at_its_own_volume() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    let game = key(&game());
    engine.command(ToEngine::NotAGame { game: game.clone() });
    assert!(engine.next_snapshot().sessions.is_empty());
    engine.until(|engine| engine.orchestrator.open.is_empty());
    assert!(is_at(&audio, 1.0));
    assert!(engine.next_snapshot().recent.is_empty());

    // It stays alone the next time it opens, until the player changes their mind.
    let again = engine.opens(GAME, "again", 1.0);
    assert!(is_at(&again, 1.0));
    engine.command(ToEngine::IsAGame { game });
    engine.reports(GAME, &again);
    assert!(is_at(&again, 0.5));
}

#[test]
fn a_change_of_mind_turns_it_back_halfway() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    let game = key(&game());
    engine.command(ToEngine::NotAGame { game: game.clone() });
    engine.until(|_| audio.slider() > 0.6);
    engine.command(ToEngine::IsAGame { game });
    engine.until(|_| is_at(&audio, 0.5));
    assert_eq!(engine.next_snapshot().sessions.len(), 1);
}

#[test]
fn what_is_not_a_game_glides_back_even_while_windows_opens_its_capture() {
    let mut engine = Engine::start();
    let audio = FakeAudio::new("game", 1.0);
    audio.opens_captures_in(Duration::from_secs(2));
    engine.reports(GAME, &audio);
    engine.catch_up();
    let stopping = Instant::now();
    engine.command(ToEngine::NotAGame { game: key(&game()) });
    let waited = stopping.elapsed();
    assert!(waited < Duration::from_millis(500), "it waited {waited:?}");

    let mut went_by = vec![audio.slider()];
    engine.until(|_| {
        went_by.push(audio.slider());
        is_at(&audio, 1.0)
    });
    went_by.dedup();
    assert!(went_by.len() > 2, "it jumped: {went_by:?}");
}

#[test]
fn the_players_own_slider_is_where_everything_starts_from() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.catch_up();
    audio.moved(ChangedBy::Mixer, 0.2);
    engine.until(|engine| (engine.journal("game").0 - 0.4).abs() < 1e-3);
    assert!(is_at(&audio, 0.2));

    // 6 dB more than Stapes would: half of what it was.
    let game = key(&game());
    engine.command(ToEngine::SetAdjustment { game, db: -6.0206 });
    assert!(is_at(&audio, 0.1));
}

#[test]
fn a_game_that_sets_its_own_volume_goes_back_under_the_gain() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.catch_up();
    audio.moved(ChangedBy::App, 0.8);
    engine.catch_up();
    assert!(is_at(&audio, 0.4));
}

#[test]
fn a_game_that_sets_its_own_volume_as_it_opens_goes_back_under_the_gain_before_windows_tells() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.catch_up();
    audio.moved_unreported(0.8);
    engine.until(|_| is_at(&audio, 0.4));

    // What Windows says much later changes nothing.
    audio.reported(ChangedBy::App, 0.8);
    engine.catch_up();
    assert!(is_at(&audio, 0.4));
}

#[test]
fn a_game_that_sets_its_own_volume_with_a_mixer_in_front_waits_for_what_windows_says() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = FakeAudio::new("game", 1.0);
    audio.mixer_in_front();
    engine.reports(GAME, &audio);
    engine.catch_up();
    audio.moved_unreported(1.0);
    engine.go_on_for(Duration::from_millis(50));
    audio.reported(ChangedBy::App, 1.0);
    engine.catch_up();
    assert!(is_at(&audio, 0.5), "it plays at {}", audio.slider());
}

#[test]
fn the_slider_stays_where_the_player_moves_it_during_a_glide() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::Ignore { game: key(&game()) });
    engine.until(|_| audio.slider() > 0.6);
    audio.moved(ChangedBy::Mixer, 0.2);
    engine.go_on_for(GLIDES_FOR * 2);
    assert!(is_at(&audio, 0.2), "it went on to {}", audio.slider());
    engine.until(|engine| (engine.journal("game").0 - 0.2).abs() < 1e-3);
}

#[test]
fn what_the_player_does_just_before_a_step_of_a_glide_is_not_lost() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = FakeAudio::new("game", 1.0);
    audio.mixer_in_front();
    engine.reports(GAME, &audio);
    engine.command(ToEngine::Ignore { game: key(&game()) });
    engine.until(|_| audio.slider() > 0.6);
    // Windows only says so after the next step went over it.
    audio.moved_unreported(0.3);
    engine.until(|_| !is_at(&audio, 0.3));
    audio.reported(ChangedBy::Mixer, 0.3);
    engine.catch_up();
    assert!(is_at(&audio, 0.3), "it is at {}", audio.slider());
}

#[test]
fn a_setting_that_changes_nothing_for_a_game_leaves_it_where_the_player_put_it() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.catch_up();
    audio.moved(ChangedBy::Mixer, 0.8);
    engine.command(ToEngine::SetBlindShield { db: -18.0 });
    assert!(is_at(&audio, 0.8), "it went to {}", audio.slider());
}

#[test]
fn a_step_windows_refuses_is_not_written_down() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::Ignore { game: key(&game()) });
    engine.until(|_| audio.slider() > 0.6);
    audio.refuse_volumes();
    let left_at = audio.slider();
    engine.go_on_for(GLIDES_FOR * 2);
    audio.close(true);
    engine.until(|engine| engine.orchestrator.open.is_empty());
    let (own, applied) = engine.journal("game");
    assert!((own - 1.0).abs() < 1e-3 && (applied - left_at).abs() < 1e-3);
}

#[test]
fn a_glide_ends_where_the_game_closes() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::Ignore { game: key(&game()) });
    engine.until(|_| audio.slider() > 0.6);
    let played_at = audio.slider();
    audio.close(true);
    engine.until(|engine| engine.orchestrator.open.is_empty());
    // What Windows shows the next time, if someone else still holds the session.
    let (own, applied) = engine.journal("game");
    assert!((own - 1.0).abs() < 1e-3);
    assert!(
        (applied - played_at).abs() < 1e-3,
        "it went on to {applied}"
    );
}

#[test]
fn a_new_volume_of_the_player_reaches_the_open_game() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    let quieter = GainPolicy::default().reference().get() + HALF;
    engine.command(ToEngine::SetReference {
        lufs: quieter.get(),
    });
    assert!(is_at(&audio, 0.25));
    let snapshot = engine.next_snapshot();
    assert!(snapshot.settings.reference_chosen);
    assert!((snapshot.reference_lufs - quieter.get()).abs() < 1e-3);
}

#[test]
fn what_the_player_chooses_while_a_game_opens_reaches_it() {
    let mut engine = Engine::remembering(twice_too_loud);
    // Its first gain is set, and the engine did not get to it yet.
    let audio = engine.opens(GAME, "game", 1.0);
    let quieter = GainPolicy::default().reference().get() + HALF;
    engine.orchestrator.on_command(ToEngine::SetReference {
        lufs: quieter.get(),
    });
    engine.catch_up();
    assert!(is_at(&audio, 0.25), "it plays at {}", audio.slider());

    let voice_chat = engine.opens(GAME, "voice chat", 1.0);
    let game = key(&game());
    engine.orchestrator.on_command(ToEngine::Ignore { game });
    engine.until(|_| is_at(&voice_chat, 1.0));
}

#[test]
fn choosing_the_first_protection_does_not_count_as_choosing_the_volume() {
    let mut engine = Engine::start();
    let audio = engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::SetBlindShield { db: -18.0 });
    assert!(is_at(&audio, under(1.0, Decibels::new(-18.0))));
    assert!(!engine.next_snapshot().settings.reference_chosen);
}

#[test]
fn what_a_launcher_plays_says_nothing_about_the_game() {
    let mut engine = Engine::start();
    let launcher = engine.opens(STEAM_LAUNCHER, "launcher", 1.0);
    launcher.play(-14.0);
    engine.until(|engine| matches!(engine.heard()[..], [Some(_)]));
    let measured_through = *engine.orchestrator.open.keys().next().unwrap();
    assert_eq!(engine.loudness(&steam_game()), None);
    // There is nothing more to hear from it, however long it stays open.
    engine.until(|_| launcher.ears() == 0);

    // The game is as protected as any other that was never heard.
    let audio = engine.opens(STEAM_GAME, "hades", 1.0);
    assert!(is_at(&audio, shield()));
    engine.catch_up();
    assert_eq!(engine.heard()[1], None);
    // The last thing heard from the launcher may still be on its way.
    engine.orchestrator.on_event(EngineEvent::Measured {
        session: measured_through,
        reading: Reading::last_word(Lufs::new(-14.0)),
    });
    assert_eq!(engine.loudness(&steam_game()), None);

    audio.play(-8.0);
    engine.until(|engine| engine.loudness(&steam_game()).is_some());
    let loudness = engine.loudness(&steam_game()).unwrap();
    assert!((loudness - -8.0).abs() < 0.3, "{loudness}");
    // The windows show one game, by the session it plays through.
    let sessions = engine.next_snapshot().sessions;
    assert_eq!(sessions.len(), 1);
    assert_eq!(engine.orchestrator.open.len(), 2);
}

#[test]
fn a_faint_menu_does_not_leave_the_game_unprotected_the_next_time() {
    let mut engine = Engine::start();
    let audio = engine.opens(GAME, "game", 1.0);
    audio.play(-40.0);
    // For now it plays at its own volume, and it is still listened to.
    engine.until(|_| is_at(&audio, 1.0));
    assert_eq!(engine.loudness(&game()), None);
    assert_eq!(engine.orchestrator.measurements.len(), 1);
    audio.close(true);
    engine.until(|engine| engine.orchestrator.open.is_empty());

    let again = engine.opens(GAME, "again", 1.0);
    assert!(is_at(&again, shield()));
    engine.catch_up();
    let snapshot = engine.next_snapshot();
    assert!(matches!(
        snapshot.sessions[0].state,
        SessionState::Measuring { .. }
    ));
}

#[test]
fn another_session_of_an_open_game_follows_what_was_heard_of_it() {
    let mut engine = Engine::remembering(twice_too_loud);
    engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::Remeasure { game: key(&game()) });
    assert_eq!(engine.loudness(&game()), None);

    let voice_chat = engine.opens(GAME, "voice chat", 1.0);
    assert!(is_at(&voice_chat, shield()));
    engine.until(|_| is_at(&voice_chat, 0.5));
    assert!(engine.orchestrator.measurements.is_empty());
}

#[test]
fn a_game_without_protection_stays_so_when_it_is_a_game_again() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    let game = key(&game());
    engine.command(ToEngine::Ignore { game: game.clone() });
    engine.command(ToEngine::NotAGame { game: game.clone() });
    engine.command(ToEngine::IsAGame { game });
    engine.until(|_| is_at(&audio, 1.0));
    let snapshot = engine.next_snapshot();
    assert_eq!(snapshot.sessions[0].state, SessionState::Ignored);
}

#[test]
fn the_interface_gets_the_state_and_then_the_meter() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    audio.play(-14.0);
    engine.command(ToEngine::Hello {
        protocol: PROTOCOL_VERSION,
    });
    let mut messages = engine.interface.iter();
    assert!(
        messages.any(|m| matches!(m, ToUi::Hello { protocol, .. } if protocol == PROTOCOL_VERSION))
    );
    assert!(
        messages.any(|m| matches!(m, ToUi::Snapshot(snapshot) if snapshot.sessions.len() == 1))
    );

    engine.command(ToEngine::WatchMeters { enabled: true });
    let mut frame = None;
    engine.until(|engine| {
        while let Ok(message) = engine.interface.try_recv() {
            if let ToUi::Meter(meter) = message {
                frame = Some(meter);
            }
        }
        frame.as_ref().is_some_and(|meter| meter.input_lufs > -15.0)
    });
    let meter = frame.unwrap();
    assert!((meter.output_lufs - meter.input_lufs - HALF.get()).abs() < 0.1);

    engine.command(ToEngine::WatchMeters { enabled: false });
    assert!(engine.orchestrator.live_meter.is_none());
}

#[test]
fn a_game_measured_while_a_window_meters_it_is_heard_once() {
    let mut engine = Engine::start();
    engine.command(ToEngine::Hello {
        protocol: PROTOCOL_VERSION,
    });
    let audio = engine.opens(GAME, "game", 1.0);
    audio.play(-14.0);
    engine.command(ToEngine::WatchMeters { enabled: true });
    let mut metered = false;
    engine.until(|engine| {
        metered |= engine
            .interface
            .try_iter()
            .any(|message| matches!(message, ToUi::Meter(_)));
        metered && engine.loudness(&game()).is_some()
    });
    // Some versions of Windows refuse a second capture of the same game.
    assert_eq!(audio.most_ears_at_once(), 1);

    engine.command(ToEngine::WatchMeters { enabled: false });
    engine.until(|_| audio.ears() == 0);
}

#[test]
fn an_interface_from_another_version_only_learns_that_it_is() {
    let mut engine = Engine::remembering(twice_too_loud);
    let audio = engine.opens(GAME, "game", 1.0);
    engine.command(ToEngine::Hello { protocol: 1 });
    assert!(matches!(engine.next_message(), ToUi::Hello { .. }));
    // What it asks for may mean something else in its version.
    engine.command(ToEngine::Ignore { game: key(&game()) });
    engine.command(ToEngine::WatchLibrary { enabled: true });
    engine.command(ToEngine::WatchMeters { enabled: true });
    engine.catch_up();
    assert_eq!(audio.ears(), 0);
    let more = engine.interface.recv_timeout(Duration::from_millis(50));
    assert!(more.is_err(), "{more:?}");

    // The one that takes its place is from this version.
    let snapshot = engine.next_snapshot();
    assert_eq!(snapshot.sessions[0].state, SessionState::Protecting);
}

#[test]
fn stopping_gives_every_volume_back() {
    let Engine {
        orchestrator,
        fast_path,
        events,
        interface,
        ..
    } = Engine::remembering(twice_too_loud);
    let stop = orchestrator.events.clone();
    let audio = FakeAudio::new("game", 0.6);
    let player = thread::spawn({
        let audio = audio.clone();
        move || {
            fast_path.on_program(audio.clone(), GAME, Instant::now(), false);
            let playing_at = audio.slider();
            let _ = stop.send(EngineEvent::Shutdown);
            playing_at
        }
    });
    orchestrator.run(&events);
    let playing_at = player.join().unwrap();
    assert!((playing_at - 0.3).abs() < 1e-3, "{playing_at}");
    assert!(is_at(&audio, 0.6));
    assert!(interface.iter().any(|m| matches!(m, ToUi::Goodbye)));
}
