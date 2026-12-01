//! The player's preferences: where each one is stored and what it defaults to.

use stapes_core::{Decibels, GainPolicy, Mode};
use stapes_ipc::{ModeView, Settings};
use stapes_store::{Store, StoreError};

/// Whether Stapes starts with Windows (on unless the player turns it off).
pub(crate) const START_WITH_WINDOWS: &str = "start_with_windows";
/// Whether the launch notice shows when a game opens (on unless turned off).
pub(crate) const LAUNCH_NOTICE: &str = "launch_notice";
const MODE: &str = "mode";
const BLIND_SHIELD: &str = "blind_shield_db";

/// The gain rules the player chose: reference, mode and blind shield.
///
/// # Errors
///
/// Fails on a database error.
pub(crate) fn policy(store: &Store) -> Result<GainPolicy, StoreError> {
    let mode = match store.setting(MODE)?.as_deref() {
        Some("levelAll") => Mode::LevelAll,
        _ => Mode::AgainstJumpScares,
    };
    let shield = store
        .setting(BLIND_SHIELD)?
        .and_then(|value| value.parse::<f32>().ok())
        .map_or(GainPolicy::DEFAULT_BLIND_SHIELD, Decibels::new);
    Ok(GainPolicy::new(store.reference()?)
        .with_mode(mode)
        .with_blind_shield(shield))
}

/// Stores the mode.
///
/// # Errors
///
/// Fails on a database error.
pub(crate) fn save_mode(store: &Store, mode: Mode) -> Result<(), StoreError> {
    store.set_setting(
        MODE,
        match mode {
            Mode::AgainstJumpScares => "againstJumpScares",
            Mode::LevelAll => "levelAll",
        },
    )
}

/// Stores the blind shield.
///
/// # Errors
///
/// Fails on a database error.
pub(crate) fn save_blind_shield(store: &Store, shield: Decibels) -> Result<(), StoreError> {
    store.set_setting(BLIND_SHIELD, &shield.get().to_string())
}

/// The mode as the interface names it.
pub(crate) const fn mode_view(mode: Mode) -> ModeView {
    match mode {
        Mode::AgainstJumpScares => ModeView::AgainstJumpScares,
        Mode::LevelAll => ModeView::LevelAll,
    }
}

/// The mode the interface asked for.
pub(crate) const fn mode(view: ModeView) -> Mode {
    match view {
        ModeView::AgainstJumpScares => Mode::AgainstJumpScares,
        ModeView::LevelAll => Mode::LevelAll,
    }
}

/// Everything Settings shows.
pub(crate) fn view(store: &Store, policy: GainPolicy) -> Settings {
    Settings {
        mode: mode_view(policy.mode()),
        jump_scare_margin_db: Mode::JUMP_SCARE_MARGIN.get(),
        blind_shield_db: policy.blind_shield().get(),
        launch_notice: store.flag(LAUNCH_NOTICE, true).unwrap_or(true),
        start_with_windows: store.flag(START_WITH_WINDOWS, true).unwrap_or(true),
    }
}

#[cfg(test)]
mod tests {
    use stapes_core::{Lufs, Reference};

    use super::*;

    #[test]
    fn a_new_player_gets_protection_against_jump_scares() {
        let store = Store::open_in_memory().unwrap();
        let policy = policy(&store).unwrap();
        assert_eq!(policy.mode(), Mode::AgainstJumpScares);
        assert_eq!(policy.blind_shield(), GainPolicy::DEFAULT_BLIND_SHIELD);
        let settings = view(&store, policy);
        assert!(settings.launch_notice && settings.start_with_windows);
    }

    #[test]
    fn the_choices_survive_a_restart() {
        let store = Store::open_in_memory().unwrap();
        store
            .set_reference(Reference::new(Lufs::new(-18.0)))
            .unwrap();
        save_mode(&store, Mode::LevelAll).unwrap();
        save_blind_shield(&store, Decibels::new(-15.0)).unwrap();
        let policy = policy(&store).unwrap();
        assert_eq!(policy.mode(), Mode::LevelAll);
        assert_eq!(policy.blind_shield(), Decibels::new(-15.0));
        assert_eq!(policy.reference().get(), Lufs::new(-18.0));
    }
}
