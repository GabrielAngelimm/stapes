//! The life of one game's audio session, from the moment it opens.
//!
//! A [`Session`] is a small state machine. The engine feeds it facts and
//! executes the [`Effect`]s it returns, in order:
//!
//! ```text
//! start ──► Holding                       (profile known: gain applied at once)
//!       └─► Measuring ──► Ramping ──► Holding
//!            (blind shield)  (3 s glide to the computed gain)
//! ```
//!
//! Time is passed in as a [`Duration`] on a monotonic clock owned by the
//! engine, so tests can drive the machine without sleeping.

use core::time::Duration;

use crate::game::GameId;
use crate::policy::{Adjustment, GainPolicy};
use crate::profile::LoudnessProfile;
use crate::units::{Decibels, Lufs};

/// Smallest gain change worth sending to the mixer while ramping.
const RAMP_STEP: Decibels = Decibels::new(0.25);

/// Identifies a session for as long as the engine runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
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
    Measuring {
        /// When measuring started.
        since: Duration,
    },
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

/// Something the engine must do on behalf of a session.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// Set the session's volume in the Windows mixer.
    SetGain(Decibels),
    /// Start capturing the game's audio to measure its loudness.
    StartMeasuring,
    /// Stop capturing the game's audio.
    StopMeasuring,
    /// Store the profile measured on this computer.
    SaveProfile(LoudnessProfile),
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
}

impl Session {
    /// Starts tracking a session the moment the game opens it.
    ///
    /// With a known profile the computed gain is applied immediately, before
    /// the game plays its first sound. Without one, the blind shield is
    /// applied and measuring starts.
    #[must_use]
    pub fn start(
        id: SessionId,
        game: GameId,
        profile: Option<LoudnessProfile>,
        adjustment: Adjustment,
        policy: GainPolicy,
        timing: Timing,
        now: Duration,
    ) -> (Self, Vec<Effect>) {
        let loudness = profile.map(|p| p.loudness);
        let (phase, gain, effects) = if let Some(loudness) = loudness {
            let gain = policy.gain_for(loudness, adjustment);
            (Phase::Holding, gain, vec![Effect::SetGain(gain)])
        } else {
            let gain = policy.blind_shield();
            (
                Phase::Measuring { since: now },
                gain,
                vec![Effect::SetGain(gain), Effect::StartMeasuring],
            )
        };
        let session = Self {
            id,
            game,
            phase,
            gain,
            loudness,
            adjustment,
            policy,
            timing,
        };
        (session, effects)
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

    /// The phase durations this session follows.
    #[must_use]
    pub const fn timing(&self) -> Timing {
        self.timing
    }

    /// A loudness reading finished. Ignored unless the session is measuring.
    #[must_use]
    pub fn on_measured(&mut self, loudness: Lufs, now: Duration) -> Vec<Effect> {
        if !matches!(self.phase, Phase::Measuring { .. }) {
            return Vec::new();
        }
        self.loudness = Some(loudness);
        let target = self.policy.gain_for(loudness, self.adjustment);
        self.phase = Phase::Ramping {
            from: self.gain,
            to: target,
            since: now,
        };
        vec![
            Effect::StopMeasuring,
            Effect::SaveProfile(LoudnessProfile::measured(loudness)),
        ]
    }

    /// Advances timed phases. Call it regularly (the engine uses ~15 Hz).
    #[must_use]
    pub fn tick(&mut self, now: Duration) -> Vec<Effect> {
        let Phase::Ramping { from, to, since } = self.phase else {
            return Vec::new();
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
    pub fn set_adjustment(&mut self, adjustment: Adjustment) -> Vec<Effect> {
        self.adjustment = adjustment;
        self.reapply()
    }

    /// The player changed the reference loudness.
    #[must_use]
    pub fn set_policy(&mut self, policy: GainPolicy) -> Vec<Effect> {
        self.policy = policy;
        self.reapply()
    }

    fn reapply(&mut self) -> Vec<Effect> {
        let Some(loudness) = self.loudness else {
            return Vec::new();
        };
        let target = self.policy.gain_for(loudness, self.adjustment);
        self.phase = Phase::Holding;
        self.move_to(target, Decibels::ZERO)
    }

    /// Sets the gain, unless it would move by less than `min_change` or not at all.
    fn move_to(&mut self, gain: Decibels, min_change: Decibels) -> Vec<Effect> {
        let change = (gain - self.gain).get().abs();
        if change <= f32::EPSILON || change < min_change.get() {
            return Vec::new();
        }
        self.gain = gain;
        vec![Effect::SetGain(gain)]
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

    const ARC_RAIDERS: Lufs = Lufs::new(-12.4);

    fn secs(s: f32) -> Duration {
        Duration::from_secs_f32(s)
    }

    fn start(profile: Option<LoudnessProfile>) -> (Session, Vec<Effect>) {
        Session::start(
            SessionId::new(1),
            GameId::Steam(SteamAppId::new(730)),
            profile,
            Adjustment::NONE,
            GainPolicy::default(),
            Timing::default(),
            Duration::ZERO,
        )
    }

    fn gain_of(effects: &[Effect]) -> Option<f32> {
        effects.iter().find_map(|e| match e {
            Effect::SetGain(g) => Some(g.get()),
            _ => None,
        })
    }

    fn close(a: Option<f32>, b: f32) -> bool {
        a.is_some_and(|a| (a - b).abs() < 1e-3)
    }

    #[test]
    fn known_game_gets_its_gain_before_the_first_sound() {
        let (session, effects) = start(Some(LoudnessProfile::community(ARC_RAIDERS, 2418)));
        assert_eq!(effects.len(), 1);
        assert!(close(gain_of(&effects), -8.6));
        assert_eq!(session.phase(), Phase::Holding);
    }

    #[test]
    fn unknown_game_starts_behind_the_blind_shield() {
        let (session, effects) = start(None);
        assert!(close(gain_of(&effects), -12.0));
        assert!(effects.contains(&Effect::StartMeasuring));
        assert!(matches!(session.phase(), Phase::Measuring { .. }));
    }

    #[test]
    fn measurement_saves_the_profile_and_glides_to_the_gain() {
        let (mut session, _) = start(None);

        let effects = session.on_measured(ARC_RAIDERS, secs(20.0));
        assert!(effects.contains(&Effect::StopMeasuring));
        assert!(effects.contains(&Effect::SaveProfile(LoudnessProfile::measured(ARC_RAIDERS))));

        let halfway = session.tick(secs(21.5));
        assert!(close(gain_of(&halfway), -10.3));

        let done = session.tick(secs(23.0));
        assert!(close(gain_of(&done), -8.6));
        assert_eq!(session.phase(), Phase::Holding);
        assert!(session.tick(secs(30.0)).is_empty());
    }

    #[test]
    fn ramp_skips_changes_too_small_to_hear() {
        let (mut session, _) = start(None);
        let _ = session.on_measured(ARC_RAIDERS, secs(20.0));
        let _ = session.tick(secs(21.0));
        assert!(session.tick(secs(21.01)).is_empty());
    }

    #[test]
    fn late_readings_are_ignored_once_the_gain_is_set() {
        let (mut session, _) = start(Some(LoudnessProfile::community(ARC_RAIDERS, 2418)));
        assert!(session.on_measured(Lufs::new(-30.0), secs(5.0)).is_empty());
    }

    #[test]
    fn fine_tuning_applies_immediately() {
        let (mut session, _) = start(Some(LoudnessProfile::community(ARC_RAIDERS, 2418)));
        let effects = session.set_adjustment(Adjustment::new(Decibels::new(-1.5)));
        assert!(close(gain_of(&effects), -10.1));
    }

    #[test]
    fn fine_tuning_waits_for_a_reading_on_unknown_games() {
        let (mut session, _) = start(None);
        assert!(
            session
                .set_adjustment(Adjustment::new(Decibels::new(-1.5)))
                .is_empty()
        );
        assert!(matches!(session.phase(), Phase::Measuring { .. }));
    }

    #[test]
    fn unchanged_settings_send_nothing_to_the_mixer() {
        let (mut session, _) = start(Some(LoudnessProfile::community(ARC_RAIDERS, 2418)));
        assert!(session.set_policy(GainPolicy::default()).is_empty());
    }
}
