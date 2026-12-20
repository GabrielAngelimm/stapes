//! Steam library folders.

use std::path::{Path, PathBuf};

use crate::vdf::{self, ParseError, Value};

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

/// The folders where Steam installs games (`D:\SteamLibrary`), from the contents of
/// `steamapps\libraryfolders.vdf`.
///
/// Which games each one has is in the manifests on disk: the list this file keeps may be
/// hours old. An entry without a `path` is skipped, so it does not hide the others.
///
/// # Errors
///
/// Fails when the file is not VDF or has no `libraryfolders` section.
pub fn library_folders(contents: &str) -> Result<Vec<PathBuf>, LibraryError> {
    let document = vdf::parse(contents)?;
    let folders = document
        .section("libraryfolders")
        .ok_or(LibraryError::MissingRoot)?
        .entries()
        .filter_map(|(_, value)| match value {
            Value::Section(folder) => folder.text("path").map(PathBuf::from),
            Value::Text(_) => None,
        })
        .collect();
    Ok(folders)
}

/// The Steam library an executable is in: the folder that has it under `steamapps\common`.
/// `None` outside of one.
#[must_use]
pub fn library_of(executable: &Path) -> Option<&Path> {
    let is = |path: &Path, name: &str| {
        path.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    executable.ancestors().skip(1).find_map(|folder| {
        let common = folder.parent()?;
        let steamapps = common.parent()?;
        if !is(common, "common") || !is(steamapps, "steamapps") {
            return None;
        }
        steamapps.parent()
    })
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
	}
	"2"
	{
		"label"		"sem caminho"
	}
}
"#;

    #[test]
    fn reads_every_library() {
        assert_eq!(
            library_folders(LIBRARY).unwrap(),
            [
                PathBuf::from(r"C:\Program Files (x86)\Steam"),
                PathBuf::from(r"D:\SteamLibrary")
            ]
        );
    }

    #[test]
    fn rejects_files_without_the_root_section() {
        assert_eq!(
            library_folders(r#""other" {}"#),
            Err(LibraryError::MissingRoot)
        );
    }

    #[test]
    fn an_executable_tells_which_library_it_is_in() {
        let library = |path| library_of(Path::new(path));
        assert_eq!(
            library(r"d:\steamlibrary\SteamApps\common\Hades II\Ship\Hades2.exe"),
            Some(Path::new(r"d:\steamlibrary"))
        );
        assert_eq!(library(r"C:\Program Files (x86)\Steam\steam.exe"), None);
        assert_eq!(library(r"C:\Games\common\Other\other.exe"), None);
    }
}
