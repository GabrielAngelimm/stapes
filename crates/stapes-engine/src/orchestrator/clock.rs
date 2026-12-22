//! The clock games glide on.

use std::time::{Duration, Instant};

/// The most a glide moves on between two looks at the clock. While a game glides, the engine
/// looks every 66 ms, and a few ms late at worst. Longer, and it was held up.
const MOST_BETWEEN_LOOKS: Duration = Duration::from_millis(100);

/// Counts only the time the engine was there to move the games. After a hold-up, a glide goes on
/// from where it was, instead of jumping to where it would be by now: nothing jumps up.
pub(super) struct Clock {
    now: Duration,
    looked: Instant,
}

impl Clock {
    pub(super) fn start() -> Self {
        Self::start_at(Instant::now())
    }

    fn start_at(at: Instant) -> Self {
        Self {
            now: Duration::ZERO,
            looked: at,
        }
    }

    /// The time now, on this clock.
    pub(super) fn now(&mut self) -> Duration {
        self.now_at(Instant::now())
    }

    /// Moves the clock on by itself.
    #[cfg(test)]
    pub(super) fn skip(&mut self, time: Duration) {
        self.now += time;
    }

    fn now_at(&mut self, at: Instant) -> Duration {
        let passed = at.saturating_duration_since(self.looked);
        self.looked = at;
        self.now += passed.min(MOST_BETWEEN_LOOKS);
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLIDE_EVERY: Duration = Duration::from_millis(66);

    #[test]
    fn it_keeps_time_while_the_engine_looks_as_often_as_it_should() {
        let started = Instant::now();
        let mut clock = Clock::start_at(started);
        for looks in 1..=50 {
            let passed = GLIDE_EVERY * looks;
            assert_eq!(clock.now_at(started + passed), passed);
        }
    }

    #[test]
    fn a_hold_up_counts_as_a_moment() {
        let started = Instant::now();
        let mut clock = Clock::start_at(started);
        let held_up = Duration::from_secs(3);
        assert_eq!(clock.now_at(started + GLIDE_EVERY), GLIDE_EVERY);
        assert_eq!(
            clock.now_at(started + GLIDE_EVERY + held_up),
            GLIDE_EVERY + MOST_BETWEEN_LOOKS
        );
        assert_eq!(
            clock.now_at(started + GLIDE_EVERY * 2 + held_up),
            GLIDE_EVERY * 2 + MOST_BETWEEN_LOOKS
        );
    }
}
