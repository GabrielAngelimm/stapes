//! Installed game metadata, from `steamapps/appmanifest_<id>.acf`.

use std::path::{Path, PathBuf};

use stapes_core::SteamAppId;

use crate::vdf::{self, ParseError};

/// What Stapes needs to know about one installed Steam game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppManifest {
    /// The game's Steam id.
    pub app_id: SteamAppId,
    /// The name shown in the Steam library.
    pub name: String,
    /// The folder under `steamapps/common` where the game lives.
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
    /// Fails when the file is not VDF, lacks `AppState`, `appid`, `name` or
    /// `installdir`, or has a non-numeric `appid`.
    pub fn parse(contents: &str) -> Result<Self, ManifestError> {
        let doc = vdf::parse(contents)?;
        let state = doc
            .section("AppState")
            .ok_or(ManifestError::MissingField("AppState"))?;
        let field = |key: &'static str| state.text(key).ok_or(ManifestError::MissingField(key));

        let raw_id = field("appid")?;
        let app_id = raw_id
            .parse()
            .map(SteamAppId::new)
            .map_err(|_| ManifestError::InvalidAppId(raw_id.to_owned()))?;

        Ok(Self {
            app_id,
            name: field("name")?.to_owned(),
            install_dir: field("installdir")?.to_owned(),
            size_on_disk: state
                .text("SizeOnDisk")
                .and_then(|bytes| bytes.parse().ok())
                .unwrap_or(0),
        })
    }

    /// The game's folder inside the given library.
    #[must_use]
    pub fn install_path(&self, library: &Path) -> PathBuf {
        library
            .join("steamapps")
            .join("common")
            .join(&self.install_dir)
    }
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
    fn builds_the_install_path_inside_the_library() {
        let manifest = AppManifest::parse(CS2).unwrap();
        let path = manifest.install_path(Path::new(r"D:\SteamLibrary"));
        assert!(path.ends_with(Path::new(
            "steamapps/common/Counter-Strike Global Offensive"
        )));
    }

    #[test]
    fn names_the_missing_field() {
        let err = AppManifest::parse(r#""AppState" { "appid" "730" "name" "X" }"#).unwrap_err();
        assert_eq!(err, ManifestError::MissingField("installdir"));
    }

    #[test]
    fn rejects_non_numeric_ids() {
        let err = AppManifest::parse(r#""AppState" { "appid" "abc" "name" "X" "installdir" "X" }"#)
            .unwrap_err();
        assert_eq!(err, ManifestError::InvalidAppId("abc".into()));
    }
}
