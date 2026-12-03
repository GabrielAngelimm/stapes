//! The engine's log: one file, kept small.

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::Mutex;

use tracing_subscriber::fmt::writer::MakeWriterExt;

/// Past this size, the log starts over and the old one is kept as `engine.previous.log`.
const KEEP_UNDER: u64 = 5 * 1024 * 1024;

/// Logs to `data_dir\logs\engine.log`, and to the console when there is one.
pub(crate) fn init(data_dir: &Path, level: &str) {
    let builder = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(level))
        .with_target(false)
        .with_ansi(false);
    match open(&data_dir.join("logs")) {
        Some(file) => builder
            .with_writer(std::io::stderr.and(Mutex::new(file)))
            .init(),
        None => builder.init(),
    }
}

fn open(folder: &Path) -> Option<File> {
    std::fs::create_dir_all(folder).ok()?;
    let path = folder.join("engine.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > KEEP_UNDER) {
        let _ = std::fs::rename(&path, folder.join("engine.previous.log"));
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}
