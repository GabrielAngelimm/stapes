//! Understanding a Steam installation.
//!
//! Everything here works on text and paths handed in by the caller, so it runs
//! and is tested on any machine. Reading files and the registry is the
//! engine's job.
//!
//! Typical flow: [`library_folders`] finds the libraries in
//! `steamapps\libraryfolders.vdf`, each `appmanifest_<id>.acf` in them is an
//! [`AppManifest`] that gives an [`InstalledGame`], and the [`Catalog`] of those
//! tells which game owns the executable that just opened an audio session.

mod catalog;
mod library;
mod manifest;
mod vdf;

pub use catalog::{Catalog, InstalledGame, is_executable, is_helper};
pub use library::{LibraryError, library_folders, library_of};
pub use manifest::{AppManifest, ManifestError, is_manifest};
pub use vdf::ParseError;
