//! Phase 0 probe: can Stapes set a game's volume before its first sound?
//!
//! Every app that opens an audio session while the probe runs gets a test gain
//! applied the instant Windows reports the session. The probe then watches the
//! session's peak meter for the first sound and records which came first.
//! Pressing Enter restores every volume it touched and writes a CSV report.
//!
//! ```text
//! stapes-probe [--gain -20] [--report fase-0.csv]
//! ```

// A command-line tool talks to the user through the terminal.
#![allow(clippy::print_stdout)]

mod report;
mod watch;

use std::io::BufRead;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

use stapes_audio_win::{Com, SessionWatcher};
use stapes_core::Decibels;

use crate::report::Report;
use crate::watch::{Opened, Skipped, Watch};

/// Settings read from the command line.
struct Options {
    gain: Decibels,
    report: PathBuf,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut options = Self {
            gain: Decibels::new(-20.0),
            report: PathBuf::from("fase-0.csv"),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--gain" => {
                    let value = args.next().ok_or("--gain precisa de um valor em dB")?;
                    let db: f32 = value
                        .parse()
                        .map_err(|_| format!("ganho inválido: {value}"))?;
                    options.gain = Decibels::new(db.min(0.0));
                }
                "--report" => {
                    options.report = args.next().ok_or("--report precisa de um caminho")?.into();
                }
                "--help" | "-h" => return Err(USAGE.to_owned()),
                other => return Err(format!("opção desconhecida: {other}\n\n{USAGE}")),
            }
        }
        Ok(options)
    }
}

const USAGE: &str = "uso: stapes-probe [--gain -20] [--report fase-0.csv]";

fn main() -> ExitCode {
    let options = match Options::parse() {
        Ok(options) => options,
        Err(message) => {
            println!("{message}");
            return ExitCode::FAILURE;
        }
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            println!("erro: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let (opened_tx, opened_rx) = mpsc::channel::<Result<Opened, Skipped>>();

    let gain = options.gain;
    let own_pid = std::process::id();
    let watcher = SessionWatcher::start(move |session, created_at| {
        // Time-critical path: decide and set the volume right here, on Windows' thread.
        let event = watch::on_session_opened(session, created_at, gain, own_pid);
        let _ = opened_tx.send(event);
    })
    .map_err(|e| e.to_string())?;

    println!("Stapes · protótipo da fase 0");
    println!(
        "Vigiando {} saída(s) de áudio. Ganho de teste: {gain}.",
        watcher.device_count()
    );
    println!("Abra um jogo agora. Cada app que abrir áudio vai aparecer aqui.");
    println!("Aperte Enter para encerrar, restaurar os volumes e gravar o relatório.\n");

    let watch = Watch::spawn(opened_rx);
    wait_for_enter();
    drop(watcher);

    let results = watch.finish();
    let report = Report::new(results);
    report.print_summary();
    report
        .write_csv(&options.report)
        .map_err(|e| format!("não consegui gravar o relatório: {e}"))?;
    println!("Relatório gravado em {}", options.report.display());
    Ok(())
}

fn wait_for_enter() {
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
}
