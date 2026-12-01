//! Understanding a Steam installation.
//!
//! Everything here works on text and paths handed in by the caller, so it runs
//! and is tested on any machine. Reading files and the registry is the
//! engine's job.
//!
//! Typical flow: parse `steamapps/libraryfolders.vdf` into [`LibraryFolder`]s,
//! parse each `appmanifest_<id>.acf` into an [`AppManifest`], build a
//! [`Catalog`], then ask it which game owns the executable that just opened an
//! audio session.

pub mod catalog;
pub mod library;
pub mod manifest;
pub mod vdf;

pub use catalog::{Catalog, CatalogEntry, is_executable};
pub use library::{LibraryError, LibraryFolder};
pub use manifest::{AppManifest, ManifestError};
pub use vdf::{ParseError, Section, Value};
