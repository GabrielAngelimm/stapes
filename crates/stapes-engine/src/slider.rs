//! A session's slider in the Windows mixer, and what it means when someone else moves it
//! (ADR 0011).

use stapes_audio_win::{ChangedBy, VolumeChange};
use stapes_core::Decibels;

use crate::ceiling::{Ceiling, same_volume};

/// How many times a session goes back to Stapes' gain after the game set its own volume.
/// Games do it when they open, or while a control of theirs moves. One that insists beyond
/// this would fight forever, so it has the last word.
const MAX_CORRECTIONS: u32 = 500;

/// Where a session's slider is, and why.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slider {
    /// Where it would be without Stapes, whose gain applies under it.
    ceiling: Ceiling,
    gain: Decibels,
    shown: f32,
    corrections: u32,
}

/// What became of a change Stapes did not make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Moved {
    /// The slider is where it was: the session was muted, or the change was told twice.
    No,
    /// The player moved it, and that is their volume from now on.
    ByPlayer,
    /// The game set its own volume. Stapes' gain goes back on, under it.
    ByGame {
        /// Where the slider has to go.
        back_to: f32,
    },
    /// The game keeps setting its own volume: Stapes stops putting its gain back.
    ByGameForGood,
}

impl Slider {
    /// The slider of a session that plays `gain` under `ceiling`.
    pub(crate) fn new(ceiling: Ceiling, gain: Decibels) -> Self {
        Self {
            ceiling,
            gain,
            shown: ceiling.amplitude(gain),
            corrections: 0,
        }
    }

    /// Where it would be without Stapes.
    pub(crate) const fn ceiling(&self) -> Ceiling {
        self.ceiling
    }

    /// Where it is.
    pub(crate) const fn shown(&self) -> f32 {
        self.shown
    }

    /// Moves to play `gain`. Returns where that is.
    pub(crate) fn play(&mut self, gain: Decibels) -> f32 {
        self.gain = gain;
        self.shown = self.ceiling.amplitude(gain);
        self.shown
    }

    /// Takes in a change Stapes did not make.
    pub(crate) fn on_change(&mut self, change: VolumeChange) -> Moved {
        if same_volume(change.amplitude, self.shown) {
            return Moved::No;
        }
        if change.by == ChangedBy::App && self.corrections < MAX_CORRECTIONS {
            // The game knows nothing of Stapes: this is the volume it would have without it.
            self.corrections += 1;
            self.ceiling = Ceiling::new(change.amplitude);
            return Moved::ByGame {
                back_to: self.play(self.gain),
            };
        }
        // Whoever moved it did so from where Stapes' gain had left it.
        self.ceiling = Ceiling::from_slider(change.amplitude, self.gain);
        self.shown = change.amplitude;
        match change.by {
            ChangedBy::Mixer => Moved::ByPlayer,
            ChangedBy::App => Moved::ByGameForGood,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Decibels = Decibels::new(-6.0206);
    const QUARTER: Decibels = Decibels::new(-12.0412);

    fn by_player(amplitude: f32) -> VolumeChange {
        VolumeChange {
            amplitude,
            by: ChangedBy::Mixer,
        }
    }

    fn by_game(amplitude: f32) -> VolumeChange {
        VolumeChange {
            amplitude,
            by: ChangedBy::App,
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_game_that_goes_to_full_volume_goes_back_behind_the_shield() {
        // For Honor's voice chat, 1.5 s after it opened.
        let mut slider = Slider::new(Ceiling::FULL, QUARTER);
        assert!(matches!(
            slider.on_change(by_game(1.0)),
            Moved::ByGame { back_to } if close(back_to, 0.25)
        ));
        assert!(close(slider.shown(), 0.25));
        assert_eq!(slider.ceiling(), Ceiling::FULL);
    }

    #[test]
    fn the_volume_a_game_chooses_is_its_ceiling() {
        let mut slider = Slider::new(Ceiling::FULL, HALF);
        assert!(matches!(
            slider.on_change(by_game(0.6)),
            Moved::ByGame { back_to } if close(back_to, 0.3)
        ));
        // Its control goes up again: the first choice does not hold it down.
        assert!(matches!(
            slider.on_change(by_game(0.8)),
            Moved::ByGame { back_to } if close(back_to, 0.4)
        ));
    }

    #[test]
    fn the_player_keeps_the_slider_where_they_left_it() {
        let mut slider = Slider::new(Ceiling::FULL, HALF);
        assert_eq!(slider.on_change(by_player(0.2)), Moved::ByPlayer);
        assert!(close(slider.shown(), 0.2));
        assert!(close(slider.ceiling().get(), 0.4));
        // And a new gain follows from there.
        assert!(close(slider.play(QUARTER), 0.1));
    }

    #[test]
    fn muting_or_hearing_twice_of_a_change_is_not_a_move() {
        let mut slider = Slider::new(Ceiling::FULL, HALF);
        assert_eq!(slider.on_change(by_player(0.5)), Moved::No);
        assert_eq!(slider.on_change(by_player(0.2)), Moved::ByPlayer);
        assert_eq!(slider.on_change(by_player(0.2)), Moved::No);
    }

    #[test]
    fn a_game_that_never_stops_insisting_has_the_last_word() {
        let mut slider = Slider::new(Ceiling::FULL, HALF);
        for _ in 0..MAX_CORRECTIONS {
            assert!(matches!(
                slider.on_change(by_game(1.0)),
                Moved::ByGame { .. }
            ));
        }
        assert_eq!(slider.on_change(by_game(1.0)), Moved::ByGameForGood);
        assert!(close(slider.shown(), 1.0));
    }
}
