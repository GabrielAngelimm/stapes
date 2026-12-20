//! The engine's command line. Players never see it: it exists for development, for tests
//! and for the installer.

use std::path::PathBuf;
use std::time::Duration;

use stapes_core::{ExecutableName, Timing};
use tracing::Level;

/// The option the Windows startup entry passes.
pub(crate) const BACKGROUND: &str = "--background";

/// What this run of the program should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Run the engine.
    Run,
    /// Log the recognized Steam games and exit.
    ListGames,
    /// Remove the Windows startup entry and exit.
    DisableAutostart,
}

/// Command-line settings.
#[derive(Debug)]
pub(crate) struct Args {
    /// Executables to manage besides the Steam games.
    pub(crate) managed: Vec<ExecutableName>,
    /// Where the database and logs live, instead of `%LOCALAPPDATA%\Stapes`.
    pub(crate) data_dir: Option<PathBuf>,
    /// How much audible sound a measurement needs.
    pub(crate) measure_for: Duration,
    /// Stop by itself after this long.
    pub(crate) run_for: Option<Duration>,
    /// Whether to recognize the Steam library.
    pub(crate) use_steam: bool,
    /// Whether to show the tray icon.
    pub(crate) use_tray: bool,
    /// Windows is starting it at sign-in: stay in the tray, without opening the main window.
    pub(crate) in_background: bool,
    /// What to do.
    pub(crate) mode: Mode,
    /// How much to log.
    pub(crate) log_level: Level,
}

impl Args {
    /// Reads the options after the program's name.
    pub(crate) fn parse(raw: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = Self {
            managed: Vec::new(),
            data_dir: None,
            measure_for: Timing::default().measure_for,
            run_for: None,
            use_steam: true,
            use_tray: true,
            in_background: false,
            mode: Mode::Run,
            log_level: Level::INFO,
        };
        let mut raw = raw.into_iter();
        while let Some(arg) = raw.next() {
            let mut value = || raw.next().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--manage" => {
                    let exe = value()?;
                    args.managed.push(
                        ExecutableName::from_path(&exe)
                            .ok_or(format!("not an executable: {exe}"))?,
                    );
                }
                "--data-dir" => args.data_dir = Some(value()?.into()),
                "--measure-seconds" => args.measure_for = seconds(&value()?)?,
                "--run-for" => args.run_for = Some(seconds(&value()?)?),
                "--no-steam" => args.use_steam = false,
                "--no-tray" => args.use_tray = false,
                BACKGROUND => args.in_background = true,
                "--list-games" => args.mode = Mode::ListGames,
                "--disable-autostart" => args.mode = Mode::DisableAutostart,
                "--verbose" => args.log_level = Level::DEBUG,
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(args)
    }

    /// Whether any option only meant for tests is there.
    pub(crate) fn is_test(&self) -> bool {
        !self.managed.is_empty()
            || self.data_dir.is_some()
            || self.measure_for != Timing::default().measure_for
            || self.run_for.is_some()
            || !self.use_steam
            || !self.use_tray
    }

    /// Whether the player opened Stapes, so they get to see it and not only a new icon in the
    /// tray. Not when Windows did, or a test.
    pub(crate) fn shows_itself(&self) -> bool {
        !self.in_background && !self.is_test()
    }
}

fn seconds(text: &str) -> Result<Duration, String> {
    text.parse()
        .map(Duration::from_secs)
        .map_err(|_| format!("not a number of seconds: {text}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Args, String> {
        Args::parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_normal_start_runs_the_engine_for_the_steam_library() {
        let args = parse("").unwrap();
        assert_eq!(args.mode, Mode::Run);
        assert!(args.use_steam && args.use_tray && !args.is_test());
        assert!(args.shows_itself());
    }

    #[test]
    fn windows_starts_it_in_the_background() {
        let args = parse(BACKGROUND).unwrap();
        assert!(args.in_background && !args.is_test() && !args.shows_itself());
    }

    #[test]
    fn the_options_for_tests_are_recognized() {
        for options in [
            "--manage C:\\tone.exe",
            "--data-dir C:\\test",
            "--measure-seconds 2",
            "--run-for 5",
            "--no-steam",
            "--no-tray",
        ] {
            let args = parse(options).unwrap();
            assert!(args.is_test() && !args.shows_itself(), "{options}");
        }
        let args = parse("--manage C:\\tone.exe --run-for 5").unwrap();
        assert_eq!(args.run_for, Some(Duration::from_secs(5)));
        assert_eq!(args.managed[0].as_str(), "tone.exe");
    }

    #[test]
    fn mistakes_are_explained() {
        assert_eq!(parse("--run-for").unwrap_err(), "--run-for needs a value");
        assert_eq!(
            parse("--run-for soon").unwrap_err(),
            "not a number of seconds: soon"
        );
        assert_eq!(parse("--loud").unwrap_err(), "unknown option --loud");
    }
}
