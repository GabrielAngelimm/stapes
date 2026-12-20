//! Installed game metadata, from `steamapps\appmanifest_<id>.acf`.

use stapes_core::SteamAppId;

use crate::vdf::{self, ParseError};

/// What Stapes needs to know about one installed Steam game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppManifest {
    /// The game's Steam id.
    pub app_id: SteamAppId,
    /// The name shown in the Steam library.
    pub name: String,
    /// The folder under `steamapps\common` where the game lives.
    pub install_dir: String,
    /// How much disk the game takes, in bytes. Zero if the manifest does not say.
    pub size_on_disk: u64,
}

/// Why an app manifest could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    /// The file is not valid VDF.
    #[error("app manifest is not valid VDF: {0}")]
    Syntax(#[from] ParseError),
    /// A required field is missing.
    #[error("app manifest has no `{0}` field")]
    MissingField(&'static str),
    /// `appid` is not a number.
    #[error("app manifest has an invalid appid `{0}`")]
    InvalidAppId(String),
}

impl AppManifest {
    /// Parses the contents of an `appmanifest_<id>.acf` file.
    ///
    /// # Errors
    ///
    /// Fails when the file is not VDF, lacks `AppState`, `appid` or `installdir`, or has a
    /// non-numeric `appid`. A game without a name goes by its folder.
    pub fn parse(contents: &str) -> Result<Self, ManifestError> {
        let document = vdf::parse(contents)?;
        let state = document
            .section("AppState")
            .ok_or(ManifestError::MissingField("AppState"))?;
        let field = |key: &'static str| {
            state
                .text(key)
                // An empty folder would make everything in the library belong to this game.
                .filter(|value| !value.is_empty())
                .ok_or(ManifestError::MissingField(key))
        };

        let raw_id = field("appid")?;
        let app_id = raw_id
            .parse()
            .map(SteamAppId::new)
            .map_err(|_| ManifestError::InvalidAppId(raw_id.to_owned()))?;
        let install_dir = field("installdir")?;

        Ok(Self {
            app_id,
            name: field("name").unwrap_or(install_dir).to_owned(),
            install_dir: install_dir.to_owned(),
            size_on_disk: state
                .text("SizeOnDisk")
                .and_then(|bytes| bytes.parse().ok())
                .unwrap_or(0),
        })
    }
}

/// Whether a file name in `steamapps` is a game's manifest.
#[must_use]
pub fn is_manifest(name: &str) -> bool {
    name.strip_prefix("appmanifest_")
        .and_then(|rest| rest.strip_suffix(".acf"))
        .is_some_and(|id| id.parse::<u32>().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CS2: &str = r#"
"AppState"
{
	"appid"		"730"
	"Universe"		"1"
	"name"		"Counter-Strike 2"
	"StateFlags"		"4"
	"installdir"		"Counter-Strike Global Offensive"
	"SizeOnDisk"		"36213713734"
}
"#;

    #[test]
    fn reads_id_name_folder_and_size() {
        let manifest = AppManifest::parse(CS2).unwrap();
        assert_eq!(manifest.app_id, SteamAppId::new(730));
        assert_eq!(manifest.name, "Counter-Strike 2");
        assert_eq!(manifest.install_dir, "Counter-Strike Global Offensive");
        assert_eq!(manifest.size_on_disk, 36_213_713_734);
    }

    #[test]
    fn names_the_field_that_is_missing_or_empty() {
        for folder in ["", r#""installdir" """#] {
            let manifest = format!(r#""AppState" {{ "appid" "730" "name" "X" {folder} }}"#);
            assert_eq!(
                AppManifest::parse(&manifest),
                Err(ManifestError::MissingField("installdir"))
            );
        }
    }

    #[test]
    fn a_game_without_a_name_goes_by_its_folder() {
        let manifest = r#""AppState" { "appid" "1145360" "name" "" "installdir" "Hades" }"#;
        assert_eq!(AppManifest::parse(manifest).unwrap().name, "Hades");
    }

    #[test]
    fn rejects_non_numeric_ids() {
        let err = AppManifest::parse(r#""AppState" { "appid" "abc" "name" "X" "installdir" "X" }"#)
            .unwrap_err();
        assert_eq!(err, ManifestError::InvalidAppId("abc".into()));
    }

    #[test]
    fn manifests_are_told_from_the_other_files_next_to_them() {
        assert!(is_manifest("appmanifest_730.acf"));
        assert!(!is_manifest("appmanifest_730.acf.tmp"));
        assert!(!is_manifest("appworkshop_730.acf"));
        assert!(!is_manifest("libraryfolders.vdf"));
    }
}
