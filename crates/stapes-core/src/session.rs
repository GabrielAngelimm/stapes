//! The life of one game's audio session, from the moment it opens.
//!
//! A [`Session`] is a small state machine. The engine feeds it facts, sets the
//! gain it answers with, and measures the game while it is [`Phase::Measuring`]:
//!
//! ```text
//! start ──► Holding                       (profile known: gain applied at once)
//!       └─► Measuring ──► Ramping ──► Holding
//!            (blind shield)  (3 s glide to the computed gain)
//! ```
//!
//! The player can tell Stapes never to turn a game down, and change their mind, at any
//! point: [`Session::ignore`] and [`Session::protect`] glide between the two.
//!
//! Time is passed in as a [`Duration`] on a monotonic clock owned by the
//! engine, so tests can drive the machine without sleeping.

use core::time::Duration;

use crate::game::GameId;
use crate::policy::{Adjustment, GainPolicy};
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
    loudness: Option<Lufs>,
    adjustment: Adjustment,
    policy: GainPolicy,
    timing: Timing,
    ignored: bool,
}

impl Session {
    /// Starts tracking a session the moment the game opens it.
    ///
    /// Its [`gain`](Self::gain) must be set at once, before the game plays its
    /// first sound: the computed one if the game's loudness is known, the blind
    /// shield if it has to be measured.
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
            Some(loudness) => (Phase::Holding, policy.gain_for(loudness, adjustment)),
            None => (Phase::Measuring, policy.blind_shield()),
        };
        Self {
            id,
            game,
            phase,
            gain,
            loudness,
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

    /// The game's loudness, once known.
    #[must_use]
    pub const fn loudness(&self) -> Option<Lufs> {
        self.loudness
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

    /// The game was measured: the gain starts gliding to the computed one. Ignored unless the
    /// session is waiting for it.
    pub fn on_measured(&mut self, loudness: Lufs, now: Duration) {
        if self.phase != Phase::Measuring {
            return;
        }
        self.loudness = Some(loudness);
        self.glide_to(self.policy.gain_for(loudness, self.adjustment), now);
    }

    /// The player wants this game never turned down: it glides back to its own volume, so it
    /// does not jump up, and no setting moves it until [`protect`](Self::protect).
    pub fn ignore(&mut self, now: Duration) {
        self.ignored = true;
        self.glide_to(Decibels::ZERO, now);
    }

    /// The player wants this game protected again. It glides to its gain or, if it was never
    /// measured, goes behind the blind shield at once to be.
    #[must_use]
    pub fn protect(&mut self, now: Duration) -> Option<Decibels> {
        self.ignored = false;
        if let Some(loudness) = self.loudness {
            self.glide_to(self.policy.gain_for(loudness, self.adjustment), now);
            return None;
        }
        self.phase = Phase::Measuring;
        self.move_to(self.policy.blind_shield(), Decibels::ZERO)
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
        self.adjustment = adjustment;
        self.reapply()
    }

    /// The player changed the reference loudness.
    #[must_use]
    pub fn set_policy(&mut self, policy: GainPolicy) -> Option<Decibels> {
        self.policy = policy;
        self.reapply()
    }

    fn reapply(&mut self) -> Option<Decibels> {
        if self.ignored {
            return None;
        }
        let target = self.policy.gain_for(self.loudness?, self.adjustment);
        self.phase = Phase::Holding;
        self.move_to(target, Decibels::ZERO)
    }

    /// Starts gliding from the current gain. [`tick`](Self::tick) does the moving.
    fn glide_to(&mut self, to: Decibels, now: Duration) {
        self.phase = Phase::Ramping {
            from: self.gain,
            to,
            since: now,
        };
    }

    /// Moves the gain, unless it would move by less than `min_change` or not at all.
    fn move_to(&mut self, gain: Decibels, min_change: Decibels) -> Option<Decibels> {
        let change = (gain - self.gain).get().abs();
        if change <= f32::EPSILON || change < min_change.get() {
            return None;
        }
        self.gain = gain;
        Some(gain)
    }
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

    const ARC_RAIDERS: Lufs = Lufs::new(-12.4);

    fn secs(s: f32) -> Duration {
        Duration::from_secs_f32(s)
    }

    fn start(loudness: Option<Lufs>) -> Session {
        Session::start(
            SessionId::new(1),
            GameId::Steam(SteamAppId::new(730)),
            loudness,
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
        session.on_measured(ARC_RAIDERS, secs(20.0));
        assert_eq!(session.loudness(), Some(ARC_RAIDERS));

        assert!(close(session.tick(secs(21.5)), -9.8));
        assert!(close(session.tick(secs(23.0)), -7.6));
        assert_eq!(session.phase(), Phase::Holding);
        assert_eq!(session.tick(secs(30.0)), None);
    }

    #[test]
    fn ramp_skips_changes_too_small_to_hear() {
        let mut session = start(None);
        session.on_measured(ARC_RAIDERS, secs(20.0));
        let _ = session.tick(secs(21.0));
        assert_eq!(session.tick(secs(21.01)), None);
    }

    #[test]
    fn late_readings_are_ignored_once_the_gain_is_set() {
        let mut session = start(Some(ARC_RAIDERS));
        session.on_measured(Lufs::new(-30.0), secs(5.0));
        assert_eq!(session.loudness(), Some(ARC_RAIDERS));
        assert_eq!(session.phase(), Phase::Holding);
    }

    #[test]
    fn fine_tuning_applies_immediately() {
        let mut session = start(Some(ARC_RAIDERS));
        let tuned = session.set_adjustment(Adjustment::new(Decibels::new(-1.5)));
        assert!(close(tuned, -9.1));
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
        session.on_measured(ARC_RAIDERS, secs(6.0));
        assert_eq!(session.loudness(), None);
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
