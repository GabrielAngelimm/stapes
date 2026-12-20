//! The log: one file and the one before it, kept small.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::Level;
use tracing_subscriber::fmt::writer::MakeWriterExt;

const FOLDER: &str = "logs";
const CURRENT: &str = "engine.log";
const PREVIOUS: &str = "engine.previous.log";

/// Past this size, the log starts over.
const KEEP_UNDER: u64 = 5 * 1024 * 1024;

/// Logs to `data_dir\logs\engine.log`, and to the console when there is one.
pub(crate) fn init(data_dir: &Path, level: Level) {
    let builder = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_target(false)
        .with_ansi(false);
    match LogFile::open(data_dir.join(FOLDER), KEEP_UNDER) {
        Ok(file) => builder.with_writer(io::stderr.and(Mutex::new(file))).init(),
        Err(error) => {
            builder.with_writer(io::stderr).init();
            tracing::warn!(%error, "nothing will be logged to a file");
        }
    }
    // With no console, a panic would end the engine without a trace.
    let default = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        tracing::error!("{panic}");
        default(panic);
    }));
}

/// The log, for another program to add lines to. Windows puts each one after the last, whoever
/// writes it.
pub(crate) fn shared(data_dir: &Path) -> io::Result<File> {
    append_to(&data_dir.join(FOLDER).join(CURRENT))
}

/// The current log. It starts over when it gets too big, and the one before it is kept.
struct LogFile {
    folder: PathBuf,
    file: File,
    size: u64,
    keep_under: u64,
}

impl LogFile {
    fn open(folder: PathBuf, keep_under: u64) -> io::Result<Self> {
        fs::create_dir_all(&folder)?;
        let file = append_to(&folder.join(CURRENT))?;
        let size = file.metadata()?.len();
        Ok(Self {
            folder,
            file,
            size,
            keep_under,
        })
    }

    fn start_over(&mut self) -> io::Result<()> {
        let path = self.folder.join(CURRENT);
        fs::rename(&path, self.folder.join(PREVIOUS))?;
        self.file = append_to(&path)?;
        self.size = 0;
        Ok(())
    }
}

impl Write for LogFile {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        if self.size > self.keep_under {
            // If something holds the file, it goes on growing until that lets go.
            let _ = self.start_over();
        }
        let written = self.file.write(line)?;
        self.size += u64::try_from(written).unwrap_or(u64::MAX);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn append_to(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temp_dir::TempDir;

    #[test]
    fn the_log_starts_over_while_the_engine_runs_and_keeps_the_one_before() {
        let folder = TempDir::new("log");
        let read = |file| fs::read_to_string(folder.path().join(file)).unwrap();
        let mut log = LogFile::open(folder.path().to_owned(), 8).unwrap();
        log.write_all(b"first\n").unwrap();
        log.write_all(b"second\n").unwrap();
        log.write_all(b"third\n").unwrap();
        assert_eq!(read(PREVIOUS), "first\nsecond\n");
        assert_eq!(read(CURRENT), "third\n");

        // Another run goes on where this one stopped.
        drop(log);
        let mut log = LogFile::open(folder.path().to_owned(), 8).unwrap();
        log.write_all(b"fourth\n").unwrap();
        assert_eq!(read(CURRENT), "third\nfourth\n");
    }
}
