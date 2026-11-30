//! Identity of a game, independent of where it is installed.

use core::fmt;

/// A Steam application id, such as `730` for Counter-Strike 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct SteamAppId(u32);

impl SteamAppId {
    /// Wraps a raw Steam application id.
    #[must_use]
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// Returns the raw id.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for SteamAppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// The file name of a game's executable, lowercased (for example `cs2.exe`).
///
/// Used for games outside Steam. The full path is deliberately dropped: the
/// same game moved to another drive must keep its profile.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct ExecutableName(String);

impl ExecutableName {
    /// Extracts the executable name from a Windows or POSIX style path.
    ///
    /// Returns `None` when the path has no file name.
    #[must_use]
    pub fn from_path(path: &str) -> Option<Self> {
        let name = path.rsplit(['\\', '/']).next()?.trim();
        if name.is_empty() {
            return None;
        }
        Some(Self(name.to_lowercase()))
    }

    /// Returns the lowercased file name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExecutableName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Stable identity of a game. Profiles, adjustments and the community
/// database are all keyed by it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GameId {
    /// A game owned through Steam.
    Steam(SteamAppId),
    /// Any other game, identified by its executable.
    Executable(ExecutableName),
}

impl fmt::Display for GameId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Steam(id) => write!(f, "steam:{id}"),
            Self::Executable(name) => write!(f, "exe:{name}"),
        }
    }
}

/// The text was not a game key (`steam:<appid>` or `exe:<name>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseGameIdError(String);

impl fmt::Display for ParseGameIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` is not a game key (expected `steam:<appid>` or `exe:<name>`)",
            self.0
        )
    }
}

impl core::error::Error for ParseGameIdError {}

impl core::str::FromStr for GameId {
    type Err = ParseGameIdError;

    /// Parses the key produced by [`GameId`]'s `Display`.
    fn from_str(key: &str) -> Result<Self, Self::Err> {
        let invalid = || ParseGameIdError(key.to_owned());
        if let Some(id) = key.strip_prefix("steam:") {
            return id
                .parse()
                .map(|id| Self::Steam(SteamAppId::new(id)))
                .map_err(|_| invalid());
        }
        if let Some(name) = key.strip_prefix("exe:") {
            return ExecutableName::from_path(name)
                .map(Self::Executable)
                .ok_or_else(invalid);
        }
        Err(invalid())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_name_comes_from_windows_paths() {
        let name = ExecutableName::from_path(r"D:\SteamLibrary\steamapps\common\Game\Bin\Game.EXE");
        assert_eq!(
            name.map(|n| n.as_str().to_owned()),
            Some("game.exe".to_owned())
        );
    }

    #[test]
    fn executable_name_rejects_empty_paths() {
        assert!(ExecutableName::from_path("").is_none());
        assert!(ExecutableName::from_path(r"C:\Games\").is_none());
    }

    #[test]
    fn game_keys_round_trip() {
        for key in ["steam:730", "exe:hades2.exe"] {
            let game: GameId = key.parse().unwrap();
            assert_eq!(game.to_string(), key);
        }
        assert!("steam:abc".parse::<GameId>().is_err());
        assert!("epic:123".parse::<GameId>().is_err());
    }

    #[test]
    fn game_id_has_a_stable_text_key() {
        assert_eq!(GameId::Steam(SteamAppId::new(730)).to_string(), "steam:730");
        let exe = ExecutableName::from_path("Launcher.exe").map(GameId::Executable);
        assert_eq!(
            exe.map(|g| g.to_string()),
            Some("exe:launcher.exe".to_owned())
        );
    }
}
