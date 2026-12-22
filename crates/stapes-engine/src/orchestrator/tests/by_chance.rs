//! Whatever happens, in any order: the player's own volume is never lost, and Stapes never plays
//! a game above it.

use std::fmt::Debug;
use std::ptr;

use super::*;

/// How many evenings are played, and how much happens in each.
const EVENINGS: u64 = 100;
const EVENTS: u32 = 40;

/// How long a glide takes, on a clock that hardly moves unless the test says so. Most things
/// happen in the middle of one.
const GLIDES_FOR: Duration = Duration::from_secs(1000);
const STEP: Duration = Duration::from_secs(150);

/// How far apart two places of a slider are when they are not the same.
const APART: f32 = 3e-3;

const NAMES: [&str; 2] = ["game", "voice chat"];

#[test]
fn the_players_volume_is_never_lost() {
    for number in 1..=EVENINGS {
        let mut evening = Evening::new(number);
        for _ in 0..EVENTS {
            evening.something_happens();
            evening.is_in_order();
        }
    }
}

/// A game with its voice chat, the player and Windows, and the engine between them.
struct Evening {
    engine: Engine,
    dice: Dice,
    sessions: [Session; 2],
    /// Whether a session opened that the engine did not get to yet.
    is_opening: bool,
    story: Vec<String>,
}

/// One session of the game. Once closed, its slider stays where Windows keeps it.
struct Session {
    audio: Arc<FakeAudio>,
    is_open: bool,
    /// Where the slider would be without Stapes.
    own: f32,
    /// Where it was before. A game that goes back there is undoing a change of its own.
    been: Vec<f32>,
}

impl Session {
    fn has_been_at(&self, volume: f32) -> bool {
        self.been.iter().any(|at| (at - volume).abs() < APART)
    }
}

/// Rolls the same numbers every time it starts from the same one (xorshift64).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u16) -> u16 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u16::try_from(self.0 % u64::from(sides)).unwrap()
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * f32::from(self.roll(10_000)) / 10_000.0
    }

    fn volume(&mut self) -> f32 {
        self.between(0.01, 1.0)
    }
}

impl Evening {
    fn new(number: u64) -> Self {
        let mut dice = Dice(number.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let known = (dice.roll(2) == 0).then(|| Lufs::new(dice.between(-34.0, -4.0)));
        let engine = Engine::with(GLIDES_FOR, |store| {
            if let Some(loudness) = known {
                store.save_reading(&game(), loudness).unwrap();
            }
        });
        let sessions = NAMES.map(|id| {
            let own = dice.volume();
            let audio = engine.opens(GAME, id, own);
            Session {
                been: vec![audio.slider()],
                audio,
                is_open: true,
                own,
            }
        });
        Self {
            engine,
            dice,
            sessions,
            is_opening: true,
            story: vec![format!("evening {number}, known at {known:?}")],
        }
    }

    fn something_happens(&mut self) {
        let game = key(&game());
        let which = usize::from(self.dice.roll(2));
        match self.dice.roll(16) {
            0 | 1 => self.the_game_moves(which),
            2 | 3 => self.the_player_moves(which),
            4 => {
                let lufs = self.dice.between(-40.0, -10.0);
                self.command(ToEngine::SetReference { lufs });
            }
            5 => {
                let db = self.dice.between(-24.0, 0.0);
                self.command(ToEngine::SetBlindShield { db });
            }
            6 => {
                let db = self.dice.between(-12.0, 12.0);
                self.command(ToEngine::SetAdjustment { game, db });
            }
            7 => self.command(ToEngine::Ignore { game }),
            8 => self.command(ToEngine::Protect { game }),
            9 => self.command(ToEngine::NotAGame { game }),
            10 => self.command(ToEngine::IsAGame { game }),
            11 => self.command(ToEngine::Remeasure { game }),
            12 => self.is_measured(which),
            13 => self.closes_or_opens(which),
            14 => {
                self.tell("a second later");
                self.engine.orchestrator.last_check -= CHECK_EVERY;
                self.goes_on();
            }
            _ => self.time_passes(),
        }
    }

    fn tell(&mut self, what: impl Debug) {
        self.story.push(format!("{what:?}"));
    }

    fn command(&mut self, command: ToEngine) {
        self.tell(&command);
        self.engine.orchestrator.on_command(command);
        self.goes_on();
    }

    /// The engine deals with everything. When it looks at the outputs again, Windows reports
    /// every open session.
    fn goes_on(&mut self) {
        self.is_opening = false;
        loop {
            let rescans = self.engine.rescans.get();
            self.engine.catch_up();
            if self.engine.rescans.get() == rescans {
                return;
            }
            for session in self.sessions.iter().filter(|session| session.is_open) {
                self.engine.reports(GAME, &session.audio);
            }
        }
    }

    fn time_passes(&mut self) {
        self.tell("time");
        self.engine.orchestrator.clock.skip(STEP);
        self.goes_on();
    }

    /// The session as the engine manages it, if it does.
    fn managed(&self, which: usize) -> Option<&Tracked> {
        let audio = Arc::as_ptr(&self.sessions[which].audio);
        let mut open = self.engine.orchestrator.open.values();
        open.find(|open| ptr::addr_eq(Arc::as_ptr(open.audio()), audio))
    }

    /// Whether the engine still has this one to let go of, or another by the same name.
    fn is_in_the_books(&self, which: usize) -> bool {
        let mut open = self.engine.orchestrator.open.values();
        open.any(|open| open.audio().instance_id() == NAMES[which])
    }

    /// The game sets its own volume. Windows may take a while to say so.
    fn the_game_moves(&mut self, which: usize) {
        let volume = self.dice.volume();
        // Right where a glide happens to be when Windows says so, it passes for a step of it.
        let is_on_the_way = self.managed(which).is_some_and(|open| {
            let (from, ceiling) = (open.slider().shown().get(), open.slider().ceiling());
            let to = ceiling.with_gain(open.session.target()).get();
            (from.min(to) - APART..from.max(to) + APART).contains(&volume)
        });
        let session = &mut self.sessions[which];
        if !session.is_open || is_on_the_way || session.has_been_at(volume) {
            return;
        }
        session.own = volume;
        self.moves(which, ChangedBy::App, volume);
    }

    /// The player drags the slider, sometimes back to where it was.
    fn the_player_moves(&mut self, which: usize) {
        self.goes_on();
        let session = &self.sessions[which];
        if !session.is_open {
            return;
        }
        let mut volume = self.dice.volume();
        let is_still = self.managed(which).is_some() && !self.engine.orchestrator.is_gliding();
        if self.dice.roll(4) == 0 && is_still {
            volume = session.been[usize::from(self.dice.roll(1000)) % session.been.len()];
        } else if session.has_been_at(volume) {
            // Right where Stapes left it, by accident: nobody could tell that it moved.
            return;
        }
        session.audio.mixer_in_front();
        self.moves(which, ChangedBy::Mixer, volume);
        let at = self.sessions[which].audio.slider();
        assert!(
            (at - volume).abs() < APART,
            "the player's slider is at {at}"
        );
        let ceiling = self.managed(which).map(|open| open.slider().ceiling());
        self.sessions[which].own = ceiling.map_or(volume, Volume::get);
    }

    fn moves(&mut self, which: usize, by: ChangedBy, volume: f32) {
        self.tell((by, which, volume));
        let audio = Arc::clone(&self.sessions[which].audio);
        audio.moved_unreported(volume);
        for _ in 0..self.dice.roll(3) {
            // Long enough for the engine to see it by itself.
            thread::sleep(Duration::from_millis(2));
            self.time_passes();
        }
        audio.reported(by, volume);
        self.goes_on();
    }

    fn is_measured(&mut self, which: usize) {
        let mut reading = Reading::last_word(Lufs::new(self.dice.between(-40.0, 0.0)));
        reading.is_final = self.dice.roll(2) == 0;
        self.tell(reading);
        if let Some(session) = self.managed(which).map(|open| open.session.id()) {
            let measured = EngineEvent::Measured { session, reading };
            self.engine.orchestrator.on_event(measured);
        }
        self.goes_on();
    }

    fn closes_or_opens(&mut self, which: usize) {
        self.tell(("closes or opens", which));
        let exits = self.dice.roll(2) == 0;
        let session = &mut self.sessions[which];
        session.is_open = !session.is_open;
        if !session.is_open {
            session.audio.close(exits);
            session.been = vec![session.audio.slider()];
            return;
        }
        // Windows does not always keep the volume it was given back.
        let kept = [session.audio.slider(), session.been[0]][usize::from(self.dice.roll(2))];
        session.audio = self.engine.opens(GAME, NAMES[which], kept);
        session.been = vec![session.audio.slider()];
        self.is_opening = true;
        if self.dice.roll(2) == 0 {
            self.goes_on();
        }
    }

    fn is_in_order(&mut self) {
        if self.is_opening {
            return;
        }
        for which in [0, 1] {
            let session = &self.sessions[which];
            let (at, own) = (session.audio.slider(), session.own);
            assert!(at < own + APART, "{which} is at {at}, above {own}");
            if let Some(open) = self.managed(which) {
                let (shown, ceiling) = (open.slider().shown(), open.slider().ceiling());
                assert!(
                    (shown.get() - at).abs() < APART,
                    "{which}: {at} for {shown}"
                );
                assert!(
                    (ceiling.get() - own).abs() < APART,
                    "{which}: {own} became {ceiling}"
                );
            } else if !session.is_open && !self.is_in_the_books(which) {
                // Or what is in the mixer is known to be Stapes' doing.
                let (ceiling, applied) = self.engine.journal(NAMES[which]);
                let is_known = (ceiling - own).abs() < APART && (applied - at).abs() < APART;
                let is_back = (at - own).abs() < APART;
                assert!(is_back || is_known, "{which}: {at} was left for {own}");
            }
            if session.is_open {
                self.sessions[which].been.push(at);
            }
        }
    }
}

impl Drop for Evening {
    fn drop(&mut self) {
        if thread::panicking() {
            eprintln!("{}", self.story.join("\n  "));
        }
    }
}
