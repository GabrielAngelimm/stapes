//! The player's preferences: where each one is stored and what it defaults to.

use stapes_core::{Decibels, GainPolicy};
use stapes_ipc::Settings;
use stapes_store::{Store, StoreError};

const BLIND_SHIELD: &str = "blind_shield_db";

/// A preference that is on until the player turns it off.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Switch {
    /// Show a notice when a game opens.
    LaunchNotice,
    /// Start Stapes with Windows.
    StartWithWindows,
}

impl Switch {
    const fn key(self) -> &'static str {
        match self {
            Self::LaunchNotice => "launch_notice",
            Self::StartWithWindows => "start_with_windows",
        }
    }

    /// Whether it is on.
    pub(crate) fn is_on(self, store: &Store) -> bool {
        store.flag(self.key(), true).unwrap_or(true)
    }

    /// Turns it on or off.
    ///
    /// # Errors
    ///
    /// Fails on a database error.
    pub(crate) fn turn(self, store: &Store, on: bool) -> Result<(), StoreError> {
        store.set_flag(self.key(), on)
    }
}

/// The gain rules the player chose.
///
/// # Errors
///
/// Fails on a database error.
pub(crate) fn policy(store: &Store) -> Result<GainPolicy, StoreError> {
    let shield = store
        .setting(BLIND_SHIELD)?
        .and_then(|value| value.parse().ok())
        .map_or(GainPolicy::DEFAULT_BLIND_SHIELD, Decibels::new);
    Ok(GainPolicy::new(store.reference()?.unwrap_or_default()).with_blind_shield(shield))
}

/// Stores what a game gets until it is measured.
///
/// # Errors
///
/// Fails on a database error.
pub(crate) fn save_blind_shield(store: &Store, shield: Decibels) -> Result<(), StoreError> {
    store.set_setting(BLIND_SHIELD, &shield.get().to_string())
}

/// Everything Settings shows.
pub(crate) fn view(store: &Store, policy: GainPolicy) -> Settings {
    Settings {
        reference_chosen: store.reference().is_ok_and(|chosen| chosen.is_some()),
        blind_shield_db: policy.blind_shield().get(),
        launch_notice: Switch::LaunchNotice.is_on(store),
        start_with_windows: Switch::StartWithWindows.is_on(store),
    }
}

#[cfg(test)]
mod tests {
    use stapes_core::{Lufs, Reference};

    use super::*;

    #[test]
    fn a_new_player_starts_at_the_default_until_they_pick_their_volume() {
        let store = Store::open_in_memory().unwrap();
        let policy = policy(&store).unwrap();
        assert_eq!(policy.reference(), Reference::DEFAULT);
        assert_eq!(policy.blind_shield(), GainPolicy::DEFAULT_BLIND_SHIELD);
        let settings = view(&store, policy);
        assert!(settings.launch_notice && settings.start_with_windows);
        assert!(!settings.reference_chosen);
    }

    #[test]
    fn the_choices_survive_a_restart() {
        let store = Store::open_in_memory().unwrap();
        store
            .set_reference(Reference::new(Lufs::new(-18.0)))
            .unwrap();
        save_blind_shield(&store, Decibels::new(-15.0)).unwrap();
        Switch::LaunchNotice.turn(&store, false).unwrap();
        let policy = policy(&store).unwrap();
        assert_eq!(policy.blind_shield(), Decibels::new(-15.0));
        assert_eq!(policy.reference().get(), Lufs::new(-18.0));
        let settings = view(&store, policy);
        assert!(settings.reference_chosen && !settings.launch_notice);
    }
}
