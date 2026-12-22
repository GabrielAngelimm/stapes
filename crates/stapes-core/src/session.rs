//! The life of one game's audio session, from the moment it opens.
//!
//! A [`Session`] is a small state machine. The engine feeds it facts, sets the
//! gain it answers with, and measures the game while it is [`Phase::Measuring`]:
//!
//! ```text
//! start ──► Holding                       (loudness known: gain applied at once)
//!       └─► Measuring ──► Ramping ──► Holding
//!            (blind shield)  (3 s glide to the computed gain)
//! ```
//!
//! A [`Reading`] that is not final takes effect too, and the engine goes on listening: if the
//! game then plays louder than that, it is turned down at once. It holds for this session only,
//! so the next one starts behind the shield again.
//!
//! The player can tell Stapes never to turn a game down, and change their mind, at any
//! point: [`Session::ignore`] and [`Session::protect`] glide between the two.
//!
//! Time is passed in as a [`Duration`] on a monotonic clock owned by the
//! engine, so tests can drive the machine without sleeping.

use core::time::Duration;

use crate::game::GameId;
use crate::policy::{Adjustment, GainPolicy};
use crate::reading::Reading;
use crate::units::{Decibels, Lufs};

/// Smallest gain change worth sending to the mixer while ramping.
const RAMP_STEP: Decibels = Decibels::new(0.25);

/// Identifies a session for as long as the engine runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(u64);

impl SessionId {
    /// Wraps a raw id.
    #[must_use]
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns the raw id.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// How long each timed phase lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    /// How much audio to measure before trusting a reading of an unknown game.
    pub measure_for: Duration,
    /// How long the glide from the blind shield to the computed gain takes.
    pub ramp_for: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            measure_for: Duration::from_secs(20),
            ramp_for: Duration::from_secs(3),
        }
    }
}

/// Where a session is in its life.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    /// Unknown game: held at the blind shield while its loudness is measured.
    Measuring,
    /// Gliding from one gain to another.
    Ramping {
        /// Gain at the start of the glide.
        from: Decibels,
        /// Gain at the end of the glide.
        to: Decibels,
        /// When the glide started.
        since: Duration,
    },
    /// Steady at the computed gain.
    Holding,
}

/// One game's audio session.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    id: SessionId,
    game: GameId,
    phase: Phase,
    gain: Decibels,
    reading: Option<Reading>,
    adjustment: Adjustment,
    policy: GainPolicy,
    timing: Timing,
    ignored: bool,
}

impl Session {
    /// Starts tracking a session the moment the game opens it.
    ///
    /// Its [`gain`](Self::gain) must be set at once, before the game plays its
    /// first sound: the computed one if it is known how loud the game is, the blind
    /// shield if not.
    #[must_use]
    pub fn start(
        id: SessionId,
        game: GameId,
        loudness: Option<Lufs>,
        adjustment: Adjustment,
        policy: GainPolicy,
        timing: Timing,
    ) -> Self {
        let (phase, gain) = match loudness {
            Some(known) => (Phase::Holding, policy.gain_for(known, adjustment)),
            None => (Phase::Measuring, policy.blind_shield()),
        };
        Self {
            id,
            game,
            phase,
            gain,
            reading: loudness.map(Reading::last_word),
            adjustment,
            policy,
            timing,
            ignored: false,
        }
    }

    /// The session's id.
    #[must_use]
    pub const fn id(&self) -> SessionId {
        self.id
    }

    /// The game that owns the session.
    #[must_use]
    pub const fn game(&self) -> &GameId {
        &self.game
    }

    /// The current phase.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// The gain currently applied in the mixer.
    #[must_use]
    pub const fn gain(&self) -> Decibels {
        self.gain
    }

    /// The gain the rules give the game: where it is or is gliding to, unless the player took
    /// its slider higher.
    #[must_use]
    pub fn target(&self) -> Decibels {
        if self.ignored {
            return Decibels::ZERO;
        }
        self.reading.map_or(self.policy.blind_shield(), |known| {
            self.policy.gain_for(known.loudness, self.adjustment)
        })
    }

    /// How loud the game is, once measured.
    #[must_use]
    pub const fn reading(&self) -> Option<Reading> {
        self.reading
    }

    /// Whether there is still something to learn by listening to the game. An ignored one
    /// plays at its own volume, however loud it is.
    #[must_use]
    pub fn needs_measuring(&self) -> bool {
        !self.ignored && self.reading.is_none_or(|reading| !reading.is_final)
    }

    /// Whether the player wants this game never turned down.
    #[must_use]
    pub const fn is_ignored(&self) -> bool {
        self.ignored
    }

    /// The phase durations this session follows.
    #[must_use]
    pub const fn timing(&self) -> Timing {
        self.timing
    }

    /// Whether the gain is on its way to another one, so [`tick`](Self::tick) has work to do.
    #[must_use]
    pub const fn is_gliding(&self) -> bool {
        matches!(self.phase, Phase::Ramping { .. })
    }

    /// The game was measured, for the first time or better than before. The gain glides to the
    /// computed one, except when the game turns out louder than it was taken for: with no
    /// shield up, that is too loud right now. Nothing moves a game the player wants left alone.
    #[must_use]
    pub fn on_measured(&mut self, reading: Reading, now: Duration) -> Option<Decibels> {
        if self.ignored {
            return None;
        }
        self.reading = Some(reading);
        let gain = self.target();
        if self.phase != Phase::Measuring && gain < self.gain {
            self.phase = Phase::Holding;
            return self.move_to(gain, Decibels::ZERO);
        }
        self.glide_to(gain, now);
        None
    }

    /// Someone else moved the game's slider, and it plays at `gain` until something changes it.
    /// A glide under way ends there, or it would take the slider back. It goes on if only the
    /// volume under the gain changed, as when the game sets its own.
    pub fn moved_to(&mut self, gain: Decibels) {
        if !is_same(gain, self.gain) {
            self.stop_gliding();
        }
        self.gain = gain;
    }

    /// Ends a glide where it is.
    pub fn stop_gliding(&mut self) {
        if self.is_gliding() {
            self.phase = Phase::Holding;
        }
    }

    /// The player wants this game never turned down: it glides back to its own volume, so it
    /// does not jump up, and no setting moves it until [`protect`](Self::protect).
    pub fn ignore(&mut self, now: Duration) {
        self.ignored = true;
        self.glide_to(self.target(), now);
    }

    /// The player wants this game protected again. It glides to its gain or, if it was never
    /// measured, goes behind the blind shield at once to be.
    #[must_use]
    pub fn protect(&mut self, now: Duration) -> Option<Decibels> {
        self.ignored = false;
        if self.reading.is_some() {
            self.glide_to(self.target(), now);
            return None;
        }
        self.phase = Phase::Measuring;
        self.move_to(self.target(), Decibels::ZERO)
    }

    /// Advances timed phases. Call it regularly while [`Phase::Ramping`] (the engine uses
    /// ~15 Hz). Like every change below, it returns the gain to set, if it is a new one.
    #[must_use]
    pub fn tick(&mut self, now: Duration) -> Option<Decibels> {
        let Phase::Ramping { from, to, since } = self.phase else {
            return None;
        };
        let progress = ramp_progress(now.saturating_sub(since), self.timing.ramp_for);
        if progress >= 1.0 {
            self.phase = Phase::Holding;
            return self.move_to(to, Decibels::ZERO);
        }
        self.move_to(from.lerp(to, progress), RAMP_STEP)
    }

    /// The player changed this game's fine tuning. Applied at once: the
    /// interface already animates the change.
    #[must_use]
    pub fn set_adjustment(&mut self, adjustment: Adjustment) -> Option<Decibels> {
        self.change_rules(|session| session.adjustment = adjustment)
    }

    /// The player changed the gain rules: how loud any game may play, or what one gets until it
    /// is measured. Applied at once too.
    #[must_use]
    pub fn set_policy(&mut self, policy: GainPolicy) -> Option<Decibels> {
        self.change_rules(|session| session.policy = policy)
    }

    /// Changes what the gain comes from. If that changes nothing for this game, it goes on as it
    /// was: gliding, or where the player took its slider.
    fn change_rules(&mut self, change: impl FnOnce(&mut Self)) -> Option<Decibels> {
        let before = self.target();
        change(self);
        let target = self.target();
        if is_same(before, target) {
            return None;
        }
        self.stop_gliding();
        self.move_to(target, Decibels::ZERO)
    }

    /// Starts gliding from the current gain, unless it is there already.
    /// [`tick`](Self::tick) does the moving.
    fn glide_to(&mut self, to: Decibels, now: Duration) {
        self.phase = if is_same(to, self.gain) {
            Phase::Holding
        } else {
            Phase::Ramping {
                from: self.gain,
                to,
                since: now,
            }
        };
    }

    /// Moves the gain, unless it would move by less than `min_change` or not at all.
    fn move_to(&mut self, gain: Decibels, min_change: Decibels) -> Option<Decibels> {
        let change = (gain - self.gain).get().abs();
        if is_same(gain, self.gain) || change < min_change.get() {
            return None;
        }
        self.gain = gain;
        Some(gain)
    }
}

fn is_same(a: Decibels, b: Decibels) -> bool {
    (a - b).get().abs() <= f32::EPSILON
}

fn ramp_progress(elapsed: Duration, length: Duration) -> f32 {
    if length.is_zero() {
        return 1.0;
    }
    (elapsed.as_secs_f32() / length.as_secs_f32()).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SteamAppId;
    use crate::policy::Reference;
    use crate::units::Lufs;

    const ARC_RAIDERS: Reading = Reading::last_word(Lufs::new(-12.4));
    /// For Honor, heard only in its menu.
    const FAINT_MENU: Reading = Reading {
        loudness: Lufs::new(-42.5),
        is_final: false,
    };

    fn secs(s: f32) -> Duration {
        Duration::from_secs_f32(s)
    }

    fn start(known: Option<Reading>) -> Session {
        Session::start(
            SessionId::new(1),
            GameId::Steam(SteamAppId::new(730)),
            known.map(|reading| reading.loudness),
            Adjustment::NONE,
            GainPolicy::default(),
            Timing::default(),
        )
    }

    fn close(gain: Option<Decibels>, db: f32) -> bool {
        gain.is_some_and(|gain| (gain.get() - db).abs() < 1e-3)
    }

    #[test]
    fn known_game_gets_its_gain_before_the_first_sound() {
        let session = start(Some(ARC_RAIDERS));
        assert!(close(Some(session.gain()), -7.6));
        assert_eq!(session.phase(), Phase::Holding);
    }

    #[test]
    fn unknown_game_starts_behind_the_blind_shield() {
        let session = start(None);
        assert!(close(Some(session.gain()), -12.0));
        assert_eq!(session.phase(), Phase::Measuring);
    }

    #[test]
    fn a_measured_game_glides_to_its_gain() {
        let mut session = start(None);
        assert!(session.needs_measuring());
        assert_eq!(session.on_measured(ARC_RAIDERS, secs(20.0)), None);
        assert_eq!(session.reading(), Some(ARC_RAIDERS));
        assert!(!session.needs_measuring());

        assert!(close(session.tick(secs(21.5)), -9.8));
        assert!(close(session.tick(secs(23.0)), -7.6));
        assert_eq!(session.phase(), Phase::Holding);
        assert_eq!(session.tick(secs(30.0)), None);
    }

    #[test]
    fn a_game_the_player_turned_up_glides_from_where_it_is() {
        let mut session = start(None);
        session.moved_to(Decibels::ZERO);
        assert_eq!(session.on_measured(ARC_RAIDERS, secs(20.0)), None);
        assert!(close(session.tick(secs(21.5)), -3.8));
        assert!(close(session.tick(secs(23.0)), -7.6));
    }

    #[test]
    fn a_glide_does_not_take_the_slider_back_from_the_player() {
        let mut session = start(None);
        let _ = session.on_measured(ARC_RAIDERS, secs(20.0));
        assert!(close(session.tick(secs(21.5)), -9.8));
        // The game moved its own volume, and is still under the same gain.
        session.moved_to(session.gain());
        assert!(session.is_gliding());

        session.moved_to(Decibels::new(-2.0));
        assert_eq!(session.tick(secs(22.0)), None);
        assert!(close(Some(session.gain()), -2.0));
    }

    #[test]
    fn a_setting_that_changes_nothing_for_the_game_does_not_cut_its_glide_short() {
        let mut session = start(None);
        let _ = session.on_measured(ARC_RAIDERS, secs(20.0));
        let gentler = GainPolicy::default().with_blind_shield(Decibels::new(-6.0));
        assert_eq!(session.set_policy(gentler), None);
        assert!(close(session.tick(secs(21.5)), -9.8));

        let quieter = GainPolicy::new(Reference::new(Lufs::new(-25.0)));
        assert!(close(session.set_policy(quieter), -12.6));
        assert!(!session.is_gliding());
    }

    #[test]
    fn nor_does_it_take_the_slider_back_from_the_player() {
        let mut session = start(Some(ARC_RAIDERS));
        session.moved_to(Decibels::new(-2.0));
        let gentler = GainPolicy::default().with_blind_shield(Decibels::new(-6.0));
        assert_eq!(session.set_policy(gentler), None);
        assert_eq!(session.set_adjustment(Adjustment::NONE), None);
        assert!(close(Some(session.gain()), -2.0));

        let tuned = session.set_adjustment(Adjustment::new(Decibels::new(-1.5)));
        assert!(close(tuned, -9.1));
    }

    #[test]
    fn ramp_skips_changes_too_small_to_hear() {
        let mut session = start(None);
        let _ = session.on_measured(ARC_RAIDERS, secs(20.0));
        let _ = session.tick(secs(21.0));
        assert_eq!(session.tick(secs(21.01)), None);
    }

    #[test]
    fn a_game_only_heard_faintly_is_turned_down_at_once_when_it_plays_louder() {
        let mut session = start(None);
        assert_eq!(session.on_measured(FAINT_MENU, secs(20.0)), None);
        assert!(close(session.tick(secs(23.0)), 0.0));
        assert!(session.needs_measuring());

        assert!(close(session.on_measured(ARC_RAIDERS, secs(60.0)), -7.6));
        assert_eq!(session.phase(), Phase::Holding);
        assert!(!session.needs_measuring());
    }

    #[test]
    fn a_game_that_turns_out_quieter_glides_up() {
        let mut session = start(Some(ARC_RAIDERS));
        let quieter = Reading::last_word(Lufs::new(-16.0));
        assert_eq!(session.on_measured(quieter, secs(0.0)), None);
        assert!(close(session.tick(secs(3.0)), -4.0));
    }

    #[test]
    fn fine_tuning_applies_immediately() {
        let mut session = start(Some(ARC_RAIDERS));
        let tuned = session.set_adjustment(Adjustment::new(Decibels::new(-1.5)));
        assert!(close(tuned, -9.1));
    }

    #[test]
    fn a_new_first_protection_reaches_the_game_being_measured() {
        let mut session = start(None);
        let stronger = GainPolicy::default().with_blind_shield(Decibels::new(-18.0));
        assert!(close(session.set_policy(stronger), -18.0));
        assert_eq!(session.phase(), Phase::Measuring);
    }

    #[test]
    fn fine_tuning_waits_for_a_reading_on_unknown_games() {
        let mut session = start(None);
        let tuned = session.set_adjustment(Adjustment::new(Decibels::new(-1.5)));
        assert_eq!(tuned, None);
        assert_eq!(session.phase(), Phase::Measuring);
    }

    #[test]
    fn an_ignored_game_glides_back_to_its_own_volume_and_stays_there() {
        let mut session = start(Some(ARC_RAIDERS));
        session.ignore(secs(10.0));
        assert!(session.is_ignored());
        assert!(close(session.tick(secs(11.5)), -3.8));
        assert!(close(session.tick(secs(13.0)), 0.0));
        assert_eq!(session.phase(), Phase::Holding);

        let quieter = GainPolicy::new(Reference::new(Lufs::new(-30.0)));
        assert_eq!(session.set_policy(quieter), None);
        let tuned = session.set_adjustment(Adjustment::new(Decibels::new(-3.0)));
        assert_eq!(tuned, None);
    }

    #[test]
    fn a_game_protected_again_glides_to_its_gain_by_the_settings_of_now() {
        let mut session = start(Some(ARC_RAIDERS));
        session.ignore(secs(0.0));
        let _ = session.tick(secs(3.0));
        let _ = session.set_policy(GainPolicy::new(Reference::new(Lufs::new(-22.4))));

        assert_eq!(session.protect(secs(10.0)), None);
        assert!(!session.is_ignored());
        assert!(close(session.tick(secs(13.0)), -10.0));
    }

    #[test]
    fn a_game_ignored_before_its_measurement_is_measured_once_protected() {
        let mut session = start(None);
        session.ignore(secs(5.0));
        assert!(!session.needs_measuring());
        assert_eq!(session.on_measured(ARC_RAIDERS, secs(6.0)), None);
        assert_eq!(session.reading(), None);
        assert!(close(session.tick(secs(8.0)), 0.0));

        assert!(close(session.protect(secs(20.0)), -12.0));
        assert_eq!(session.phase(), Phase::Measuring);
    }

    #[test]
    fn unchanged_settings_send_nothing_to_the_mixer() {
        let mut session = start(Some(ARC_RAIDERS));
        assert_eq!(session.set_policy(GainPolicy::default()), None);
    }
}
