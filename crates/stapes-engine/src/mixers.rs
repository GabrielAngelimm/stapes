//! Mixers that move a game's slider without signing the change, as if the game had (ADR 0013).

use stapes_audio_win::ChangedBy;
use stapes_core::ExecutableName;
use stapes_win::{process, window};

/// Mixers that can change a volume without signing it (ADR 0013).
const UNSIGNED: [&str; 2] = ["systemsettings.exe", "eartrumpet.exe"];
/// The volume mixer of Windows, which signs its changes.
const SIGNING: &str = "sndvol.exe";

/// Who made a change with this signature, given the program the player is using.
pub(crate) fn who_changed(
    signed: ChangedBy,
    program_in_front: impl FnOnce() -> Option<ExecutableName>,
) -> ChangedBy {
    match signed {
        ChangedBy::Mixer => ChangedBy::Mixer,
        ChangedBy::App => match program_in_front() {
            Some(program) if UNSIGNED.contains(&program.as_str()) => ChangedBy::Mixer,
            _ => ChangedBy::App,
        },
    }
}

/// Who moved a slider, for a change Windows has not reported yet, so it carries no signature.
/// With a mixer in front, the player may be dragging it.
pub(crate) fn who_moved(program_in_front: impl FnOnce() -> Option<ExecutableName>) -> ChangedBy {
    match program_in_front() {
        Some(program) if program.as_str() == SIGNING || UNSIGNED.contains(&program.as_str()) => {
            ChangedBy::Mixer
        }
        _ => ChangedBy::App,
    }
}

/// The program the player is using.
pub(crate) fn program_in_front() -> Option<ExecutableName> {
    let path = process::executable_path(window::process_in_front()?)?;
    ExecutableName::from_path(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsigned_change_with(program: &str) -> ChangedBy {
        who_changed(ChangedBy::App, || ExecutableName::from_path(program))
    }

    #[test]
    fn an_unsigned_change_is_the_players_with_one_of_these_mixers_in_front() {
        let settings = r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe";
        assert_eq!(unsigned_change_with(settings), ChangedBy::Mixer);
        let ear_trumpet = r"C:\Program Files\EarTrumpet\EarTrumpet.exe";
        assert_eq!(unsigned_change_with(ear_trumpet), ChangedBy::Mixer);
    }

    #[test]
    fn otherwise_it_is_the_games_even_in_the_background() {
        assert_eq!(unsigned_change_with(r"D:\Games\Hades.exe"), ChangedBy::App);
        let browser = r"C:\Program Files\Browser\browser.exe";
        assert_eq!(unsigned_change_with(browser), ChangedBy::App);
        assert_eq!(who_changed(ChangedBy::App, || None), ChangedBy::App);
    }

    #[test]
    fn a_move_not_reported_yet_is_the_players_with_any_mixer_in_front() {
        let moved_with = |program| who_moved(|| ExecutableName::from_path(program));
        assert_eq!(
            moved_with(r"C:\Windows\System32\SndVol.exe"),
            ChangedBy::Mixer
        );
        let settings = r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe";
        assert_eq!(moved_with(settings), ChangedBy::Mixer);
        assert_eq!(moved_with(r"D:\Games\Hades.exe"), ChangedBy::App);
        assert_eq!(who_moved(|| None), ChangedBy::App);
    }

    #[test]
    fn a_signed_change_needs_no_second_look() {
        let by = who_changed(ChangedBy::Mixer, || panic!("looked at what is in front"));
        assert_eq!(by, ChangedBy::Mixer);
    }
}
