//! Steam library folders, from `steamapps/libraryfolders.vdf`.

use std::path::PathBuf;

use stapes_core::SteamAppId;

use crate::vdf::{self, ParseError, Value};

/// One drive or folder where Steam installs games.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryFolder {
    /// Root of the library, such as `D:\SteamLibrary`.
    pub path: PathBuf,
    /// Games installed in this library.
    pub apps: Vec<SteamAppId>,
}

/// Why `libraryfolders.vdf` could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LibraryError {
    /// The file is not valid VDF.
    #[error("libraryfolders.vdf is not valid VDF: {0}")]
    Syntax(#[from] ParseError),
    /// The file has no `libraryfolders` section.
    #[error("libraryfolders.vdf has no `libraryfolders` section")]
    MissingRoot,
}

impl LibraryFolder {
    /// Parses the contents of `libraryfolders.vdf`.
    ///
    /// Entries without a `path` are skipped, as are app ids that are not
    /// numbers: one odd entry should not hide the rest of the library.
    ///
    /// # Errors
    ///
    /// Fails when the file is not VDF or has no `libraryfolders` section.
    pub fn parse_all(contents: &str) -> Result<Vec<Self>, LibraryError> {
        let doc = vdf::parse(contents)?;
        let root = doc
            .section("libraryfolders")
            .ok_or(LibraryError::MissingRoot)?;
        let folders = root
            .entries()
            .filter_map(|(_, value)| match value {
                Value::Section(folder) => Some(folder),
                Value::Text(_) => None,
            })
            .filter_map(|folder| {
                let path = PathBuf::from(folder.text("path")?);
                let apps = folder
                    .section("apps")
                    .map(|apps| {
                        apps.entries()
                            .filter_map(|(id, _)| id.parse().ok().map(SteamAppId::new))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(Self { path, apps })
            })
            .collect();
        Ok(folders)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"contentid"		"4283520951038112839"
		"totalsize"		"0"
		"apps"
		{
			"228980"		"191289472"
			"730"		"36213713734"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"label"		"Jogos"
		"apps"
		{
			"359550"		"84022734912"
		}
	}
	"2"
	{
		"label"		"sem caminho"
	}
}
"#;

    #[test]
    fn reads_every_library_and_its_games() {
        let folders = LibraryFolder::parse_all(LIBRARY).unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(
            folders[0].path,
            PathBuf::from(r"C:\Program Files (x86)\Steam")
        );
        assert_eq!(
            folders[0].apps,
            vec![SteamAppId::new(228_980), SteamAppId::new(730)]
        );
        assert_eq!(folders[1].apps, vec![SteamAppId::new(359_550)]);
    }

    #[test]
    fn rejects_files_without_the_root_section() {
        assert_eq!(
            LibraryFolder::parse_all(r#""other" {}"#),
            Err(LibraryError::MissingRoot)
        );
    }
}
