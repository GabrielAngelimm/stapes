//! A session's slider in the Windows mixer, and what it means when someone else moves it
//! (ADR 0011).

use stapes_audio_win::{ChangedBy, VolumeChange};
use stapes_core::{Decibels, Volume};

/// How many times in a row a session goes back to Stapes' gain after the game set its own volume.
/// Games do it when they open, when they go to the background, or while a control of theirs
/// moves. One that insists beyond this would fight forever, so it has the last word.
const MAX_CORRECTIONS: u32 = 500;

/// How many of the places where the slider rested are remembered.
const MAX_RESTS: usize = 4;

/// Where a session's slider is, and why.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slider {
    /// Where it would be without Stapes, whose gain applies under it.
    ceiling: Volume,
    /// The gain in effect: the player may have dragged the slider above what Stapes allows.
    gain: Decibels,
    shown: Volume,
    /// Where it rested before, the oldest first.
    rests: Vec<Rest>,
    /// How many times in a row it went back under the gain.
    corrections: u32,
    /// Whether it did since it last settled.
    is_contested: bool,
}

/// A place where the slider stayed for a while.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rest {
    shown: Volume,
    ceiling: Volume,
}

/// What became of a change Stapes did not make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Moved {
    /// The slider is where it was: the session was muted, or the change was told twice.
    No,
    /// The player moved it, and that is their volume from now on.
    ByPlayer,
    /// The game set its own volume, which is the ceiling from now on.
    ByGame {
        /// Where the slider has to go for Stapes' gain to be under it, if it is not there.
        back_to: Option<Volume>,
    },
    /// The game set its own volume once too often: from now on it stays where the game puts it.
    ByGameForGood,
}

impl Slider {
    /// The slider of a session that plays `gain` under `ceiling`.
    pub(crate) fn new(ceiling: Volume, gain: Decibels) -> Self {
        let mut slider = Self {
            ceiling,
            gain,
            shown: ceiling.with_gain(gain),
            rests: Vec::new(),
            corrections: 0,
            is_contested: false,
        };
        slider.settle();
        slider
    }

    /// Where it would be without Stapes.
    pub(crate) const fn ceiling(&self) -> Volume {
        self.ceiling
    }

    /// Where it is.
    pub(crate) const fn shown(&self) -> Volume {
        self.shown
    }

    /// The gain the game plays at, under its ceiling.
    pub(crate) const fn gain(&self) -> Decibels {
        self.gain
    }

    /// Stapes moved it to play `gain`.
    pub(crate) fn play(&mut self, gain: Decibels) {
        self.gain = gain;
        self.go_under_gain();
    }

    /// Remembers where the slider is as a place it rests at. Call it now and then.
    pub(crate) fn settle(&mut self) {
        let is_contested = std::mem::take(&mut self.is_contested);
        if !is_contested && self.corrections < MAX_CORRECTIONS {
            self.corrections = 0;
        }
        let (shown, ceiling) = (self.shown, self.ceiling);
        self.rests.retain(|rest| !rest.shown.is_same_as(shown));
        self.rests.push(Rest { shown, ceiling });
        if self.rests.len() > MAX_RESTS {
            self.rests.remove(0);
        }
    }

    /// Takes in a change Stapes did not make, to a slider it wants to play at `target`.
    pub(crate) fn on_change(&mut self, change: VolumeChange, target: Decibels) -> Moved {
        let VolumeChange { volume, by } = change;
        if volume.is_same_as(self.shown) {
            return Moved::No;
        }
        if by == ChangedBy::Mixer {
            self.follow(volume, target);
            return Moved::ByPlayer;
        }
        if self.corrections >= MAX_CORRECTIONS {
            self.follow(volume, target);
            return Moved::ByGame { back_to: None };
        }
        self.ceiling = self.ceiling_of(volume);
        if self.go_under_gain().is_same_as(volume) {
            return Moved::ByGame { back_to: None };
        }
        self.corrections += 1;
        self.is_contested = true;
        if self.corrections == MAX_CORRECTIONS {
            self.follow(volume, target);
            return Moved::ByGameForGood;
        }
        Moved::ByGame {
            back_to: Some(self.shown),
        }
    }

    /// The volume a game has in mind when it puts its slider at `volume`. The game knows nothing
    /// of Stapes, so that is the volume it would have without it. Unless the slider rested right
    /// there before: the game is undoing a change of its own (it went silent in the background,
    /// say), and it took Stapes' gain for a part of its volume.
    fn ceiling_of(&self, volume: Volume) -> Volume {
        self.rests
            .iter()
            .rev()
            .find(|rest| rest.shown.is_same_as(volume))
            .map_or(volume, |rest| rest.ceiling)
    }

    fn go_under_gain(&mut self) -> Volume {
        self.shown = self.ceiling.with_gain(self.gain);
        self.shown
    }

    /// Stays where someone else left it. That is the volume they want under Stapes' gain, so it
    /// plays at `target` there, even if it was still on its way to it, unless the ceiling this
    /// takes is higher than the mixer goes. Only the place they leave it at counts, and not the
    /// ones a drag goes through.
    fn follow(&mut self, volume: Volume, target: Decibels) {
        self.ceiling = volume.without_gain(target);
        self.shown = volume;
        self.gain = if self.ceiling.with_gain(target).is_same_as(volume) {
            target
        } else {
            volume.to_gain()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Decibels = Decibels::new(-6.0206);
    const QUARTER: Decibels = Decibels::new(-12.0412);

    fn by_player(volume: f32) -> VolumeChange {
        VolumeChange {
            volume: Volume::new(volume),
            by: ChangedBy::Mixer,
        }
    }

    fn by_game(volume: f32) -> VolumeChange {
        VolumeChange {
            volume: Volume::new(volume),
            by: ChangedBy::App,
        }
    }

    fn is_at(volume: Volume, expected: f32) -> bool {
        volume.is_same_as(Volume::new(expected))
    }

    fn goes_back_to(moved: Moved, expected: f32) -> bool {
        matches!(moved, Moved::ByGame { back_to: Some(back_to) } if is_at(back_to, expected))
    }

    #[test]
    fn a_game_that_goes_to_full_volume_goes_back_behind_the_shield() {
        // For Honor's voice chat, 1.5 s after it opened.
        let mut slider = Slider::new(Volume::FULL, QUARTER);
        assert!(goes_back_to(slider.on_change(by_game(1.0), QUARTER), 0.25));
        assert!(is_at(slider.shown(), 0.25));
        assert_eq!(slider.ceiling(), Volume::FULL);
    }

    #[test]
    fn the_volume_a_game_chooses_is_its_ceiling() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        assert!(goes_back_to(slider.on_change(by_game(0.6), HALF), 0.3));
        // Its control goes up again: the first choice does not hold it down.
        assert!(goes_back_to(slider.on_change(by_game(0.8), HALF), 0.4));
    }

    #[test]
    fn a_game_stapes_does_not_turn_down_is_left_where_it_wants_to_be() {
        let mut slider = Slider::new(Volume::FULL, Decibels::ZERO);
        for volume in [0.6, 0.7, 0.8] {
            let moved = slider.on_change(by_game(volume), Decibels::ZERO);
            assert_eq!(moved, Moved::ByGame { back_to: None });
            assert!(is_at(slider.ceiling(), volume));
        }
        assert_eq!(slider.corrections, 0);
    }

    #[test]
    fn a_game_that_goes_silent_and_comes_back_is_not_turned_down_again() {
        let mut slider = Slider::new(Volume::FULL, QUARTER);
        for _ in 0..3 {
            // It saves the volume it sees (Stapes' 25%), goes silent, and puts it back later.
            slider.on_change(by_game(0.0), QUARTER);
            slider.settle();
            let moved = slider.on_change(by_game(0.25), QUARTER);
            assert_eq!(moved, Moved::ByGame { back_to: None });
            assert_eq!(slider.ceiling(), Volume::FULL);
            assert!(is_at(slider.shown(), 0.25));
        }
    }

    #[test]
    fn the_same_goes_for_a_game_that_only_gets_quieter_in_the_background() {
        let mut slider = Slider::new(Volume::FULL, QUARTER);
        assert!(goes_back_to(slider.on_change(by_game(0.1), QUARTER), 0.025));
        slider.settle();
        assert_eq!(
            slider.on_change(by_game(0.25), QUARTER),
            Moved::ByGame { back_to: None }
        );
        assert_eq!(slider.ceiling(), Volume::FULL);
    }

    #[test]
    fn the_player_keeps_the_slider_where_they_left_it() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        assert_eq!(slider.on_change(by_player(0.2), HALF), Moved::ByPlayer);
        assert!(is_at(slider.shown(), 0.2));
        assert!(is_at(slider.ceiling(), 0.4));
        assert_eq!(slider.gain(), HALF);
        // And a new gain follows from there.
        slider.play(QUARTER);
        assert!(is_at(slider.shown(), 0.1));
    }

    #[test]
    fn a_slider_the_player_moves_on_its_way_to_a_gain_plays_at_that_gain() {
        let mut slider = Slider::new(Volume::FULL, QUARTER);
        assert_eq!(slider.on_change(by_player(0.2), HALF), Moved::ByPlayer);
        assert!(is_at(slider.shown(), 0.2));
        assert!(is_at(slider.ceiling(), 0.4));
        assert_eq!(slider.gain(), HALF);
    }

    #[test]
    fn dragging_it_above_what_the_gain_allows_changes_the_gain() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        assert_eq!(slider.on_change(by_player(0.8), HALF), Moved::ByPlayer);
        assert_eq!(slider.ceiling(), Volume::FULL);
        assert!(is_at(slider.shown(), 0.8));
        assert!((slider.gain().get() - -1.938).abs() < 1e-2);
    }

    #[test]
    fn only_where_a_drag_ends_counts() {
        let mut straight = Slider::new(Volume::FULL, QUARTER);
        straight.on_change(by_player(0.4), QUARTER);
        let mut wandering = Slider::new(Volume::FULL, QUARTER);
        for volume in [0.3, 0.7, 1.0, 0.8, 0.4] {
            wandering.on_change(by_player(volume), QUARTER);
        }
        assert_eq!(wandering, straight);
        assert_eq!(wandering.ceiling(), Volume::FULL);

        wandering.on_change(by_player(0.1), QUARTER);
        assert!(is_at(wandering.ceiling(), 0.4));
        assert_eq!(wandering.gain(), QUARTER);
    }

    #[test]
    fn a_game_that_sets_its_volume_does_not_undo_what_the_player_dragged() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        slider.on_change(by_player(0.8), HALF);
        assert!(goes_back_to(slider.on_change(by_game(1.0), HALF), 0.8));
        assert!(goes_back_to(slider.on_change(by_game(0.6), HALF), 0.48));
    }

    #[test]
    fn muting_or_hearing_twice_of_a_change_is_not_a_move() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        assert_eq!(slider.on_change(by_player(0.5), HALF), Moved::No);
        assert_eq!(slider.on_change(by_player(0.2), HALF), Moved::ByPlayer);
        assert_eq!(slider.on_change(by_player(0.2), HALF), Moved::No);
    }

    #[test]
    fn a_game_that_never_stops_insisting_has_the_last_word() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        for _ in 1..MAX_CORRECTIONS {
            assert!(goes_back_to(slider.on_change(by_game(1.0), HALF), 0.5));
            slider.settle();
        }
        assert_eq!(slider.on_change(by_game(1.0), HALF), Moved::ByGameForGood);
        assert!(is_at(slider.shown(), 1.0));
        slider.settle();
        slider.settle();
        // It is told once.
        let moved = slider.on_change(by_game(0.9), HALF);
        assert_eq!(moved, Moved::ByGame { back_to: None });
        assert!(is_at(slider.shown(), 0.9));
    }

    #[test]
    fn a_game_that_sets_its_volume_now_and_then_never_runs_out_of_corrections() {
        let mut slider = Slider::new(Volume::FULL, HALF);
        for _ in 0..2 * MAX_CORRECTIONS {
            assert!(goes_back_to(slider.on_change(by_game(1.0), HALF), 0.5));
            slider.settle();
            slider.settle();
        }
    }
}
