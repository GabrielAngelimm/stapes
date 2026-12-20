//! How loud a game is.

use core::time::Duration;

use stapes_core::{Decibels, Lufs, Reading};

use crate::meter::{Format, LoudnessError, LoudnessMeter};

/// What a game plays below this, over 400 ms, does not count: loading screens, intros and
/// faint ambience. Menus and matches sit around −20 to −30 LUFS. Rainbow Six Siege once read
/// −50.5 LUFS on its loading screen, which would have left the game unprotected.
const AUDIBLE_FROM: Lufs = Lufs::new(-45.0);
/// A game that reads below this was hardly heard: a quiet menu, or a volume turned down inside
/// the game. No game is made this quiet, so the reading counts only until a louder one.
const TRUSTED_FROM: Lufs = Lufs::new(-35.0);
/// How much louder than the reading in effect another one has to be to replace it.
const CLEARLY_LOUDER: Decibels = Decibels::new(3.0);
/// How long a game may play louder than a faint reading before that one is replaced.
const STARTLES_AFTER: Duration = Duration::from_millis(500);
/// A game that has been quiet for this long is resting: minimized, most of the time.
const RESTS_AFTER: Duration = Duration::from_secs(5);

/// Listens to a game until it knows how loud the game is.
///
/// Feed it what the game plays, as loud as the game makes it, without the mixer's volume. Only
/// audible moments count, and it takes a whole window of them.
///
/// A reading too faint to trust is not final, and holds only until the game plays louder. Then
/// half a second is enough to replace it, because the game is playing unprotected.
pub struct GameMeter {
    /// How much audible sound a reading takes.
    window: Duration,
    /// The last 400 ms: whether this moment is audible.
    now: LoudnessMeter,
    /// The audible moments since the window started.
    audible: LoudnessMeter,
    /// How much of them was as loud as a reading has to be to be trusted.
    loud: Duration,
    /// How much was heard since the last audible moment.
    quiet: Duration,
    /// The reading in effect.
    reading: Option<Lufs>,
    /// Samples waiting to complete a block.
    pending: Vec<f32>,
    /// Samples in a block: the 100 ms the standard advances at a time.
    block: usize,
}

impl GameMeter {
    /// How long a block of audio is.
    const BLOCK: Duration = Duration::from_millis(100);

    /// Creates a meter that needs `window` of audible sound. `reading` is what is already known
    /// about the game, if an earlier meter could not have the last word.
    ///
    /// # Errors
    ///
    /// Fails for formats with no channels or a zero sample rate.
    pub fn new(
        format: Format,
        window: Duration,
        reading: Option<Lufs>,
    ) -> Result<Self, LoudnessError> {
        let frames = usize::try_from(format.sample_rate / 10).unwrap_or(usize::MAX);
        Ok(Self {
            window,
            now: LoudnessMeter::momentary_only(format)?,
            audible: LoudnessMeter::new(format)?,
            loud: Duration::ZERO,
            quiet: Duration::ZERO,
            reading,
            pending: Vec::new(),
            block: frames * usize::from(format.channels),
        })
    }

    /// Takes in what the game just played. Returns the reading it led to, if it led to one.
    ///
    /// # Errors
    ///
    /// Fails if the underlying meter does.
    pub fn push(&mut self, interleaved: &[f32]) -> Result<Option<Reading>, LoudnessError> {
        self.pending.extend_from_slice(interleaved);
        let mut news = None;
        let complete = self.pending.len() - self.pending.len() % self.block;
        let blocks: Vec<f32> = self.pending.drain(..complete).collect();
        for block in blocks.chunks_exact(self.block) {
            news = self.push_block(block)?.or(news);
        }
        Ok(news)
    }

    fn push_block(&mut self, block: &[f32]) -> Result<Option<Reading>, LoudnessError> {
        self.now.push(block)?;
        let Some(moment) = self.now.momentary().filter(|now| *now >= AUDIBLE_FROM) else {
            self.quiet += Self::BLOCK;
            return Ok(None);
        };
        self.quiet = Duration::ZERO;
        self.audible.push(block)?;
        if moment >= TRUSTED_FROM {
            self.loud += Self::BLOCK;
        }
        Ok(self.conclude())
    }

    fn conclude(&mut self) -> Option<Reading> {
        let is_whole = self.audible() >= self.window;
        let is_urgent = self.reading.is_some() && self.loud >= STARTLES_AFTER;
        if !is_whole && !is_urgent {
            return None;
        }
        let loudness = self.audible.integrated()?;
        let is_trusted = loudness >= TRUSTED_FROM;
        if is_whole && is_trusted && self.loud >= self.window / 2 {
            return Some(Reading {
                loudness,
                is_final: true,
            });
        }
        if is_whole && !is_trusted {
            // What comes next is judged on its own, not diluted in hours of faint sound.
            self.audible.reset();
            self.loud = Duration::ZERO;
        }
        if self
            .reading
            .is_some_and(|known| loudness < known + CLEARLY_LOUDER)
        {
            return None;
        }
        self.reading = Some(loudness);
        Some(Reading {
            loudness,
            is_final: false,
        })
    }

    /// How much audible sound the current window has.
    #[must_use]
    pub fn audible(&self) -> Duration {
        self.audible.heard()
    }

    /// Whether the game has been quiet for so long that it is enough to check on it now and
    /// then: what is lost in between does not count anyway.
    #[must_use]
    pub fn is_resting(&self) -> bool {
        self.quiet >= RESTS_AFTER
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{STEREO, second_of};

    const WINDOW: Duration = Duration::from_secs(20);

    fn new_game() -> GameMeter {
        GameMeter::new(STEREO, WINDOW, None).unwrap()
    }

    /// Plays a steady tone for `seconds`. Returns the last reading it led to, and after how
    /// many seconds.
    fn play(meter: &mut GameMeter, seconds: u32, loudness: f32) -> Option<(Reading, u32)> {
        let second = second_of(loudness);
        let mut last = None;
        for elapsed in 1..=seconds {
            // In packets of 10 ms, as Windows delivers them.
            for packet in second.chunks(960) {
                if let Some(reading) = meter.push(packet).unwrap() {
                    last = Some((reading, elapsed));
                }
            }
        }
        last
    }

    fn is(reading: Option<(Reading, u32)>, loudness: f32, is_final: bool) -> bool {
        reading.is_some_and(|(reading, _)| {
            (reading.loudness.get() - loudness).abs() < 0.5 && reading.is_final == is_final
        })
    }

    #[test]
    fn a_game_playing_at_its_level_is_measured_after_one_window() {
        let mut meter = new_game();
        assert_eq!(play(&mut meter, 19, -24.0), None);
        assert_eq!(meter.audible(), Duration::from_secs(19));
        assert!(is(play(&mut meter, 1, -24.0), -24.0, true));
    }

    #[test]
    fn a_loading_screen_does_not_count() {
        let mut meter = new_game();
        assert_eq!(play(&mut meter, 40, -50.5), None);
        assert_eq!(meter.audible(), Duration::ZERO);
        assert_eq!(play(&mut meter, 19, -24.0), None);
        assert!(is(play(&mut meter, 2, -24.0), -24.0, true));
    }

    #[test]
    fn twenty_minutes_of_background_noise_do_not_make_a_loud_game_quiet() {
        // Integrating everything heard would read about −37 LUFS.
        let mut meter = new_game();
        assert_eq!(play(&mut meter, 20 * 60, -46.0), None);
        assert!(is(play(&mut meter, 21, -20.0), -20.0, true));
    }

    #[test]
    fn a_faint_menu_is_not_the_last_word() {
        let mut meter = new_game();
        // A bit over 20 s: this faint, the first instants do not reach the audible level yet.
        assert!(is(play(&mut meter, 21, -42.5), -42.5, false));
        // Still in the menu: nothing new to say, however long it takes.
        assert_eq!(play(&mut meter, 300, -42.5), None);
        // The match starts. It is playing unprotected, so there is no window to wait for.
        let (early, _) = play(&mut meter, 1, -15.0).unwrap();
        assert!(early.loudness.get() > -18.0 && !early.is_final);
        assert!(is(play(&mut meter, 20, -15.0), -15.0, true));
    }

    #[test]
    fn a_game_known_to_be_faint_is_listened_to_again() {
        let mut meter = GameMeter::new(STEREO, WINDOW, Some(Lufs::new(-42.5))).unwrap();
        assert_eq!(play(&mut meter, 60, -42.0), None);
        let (early, _) = play(&mut meter, 1, -18.0).unwrap();
        assert!(early.loudness.get() > -21.0 && !early.is_final);
    }

    #[test]
    fn a_single_bang_in_a_faint_game_is_not_the_last_word() {
        let mut meter = new_game();
        play(&mut meter, 35, -43.0);
        play(&mut meter, 4, -20.0);
        let after = play(&mut meter, 10, -43.0);
        assert!(after.is_none_or(|(reading, _)| !reading.is_final));
    }

    #[test]
    fn a_game_left_minimized_for_an_hour_carries_on_where_it_was() {
        let mut meter = new_game();
        play(&mut meter, 12, -24.0);
        assert!(!meter.is_resting());
        let silence = vec![0.0; second_of(0.0).len()];
        for _ in 0..3600 {
            assert_eq!(meter.push(&silence).unwrap(), None);
        }
        assert!(meter.is_resting());
        // The first 400 ms back are still mostly silence.
        assert!(is(play(&mut meter, 9, -24.0), -24.0, true));
        assert!(!meter.is_resting());
    }
}
