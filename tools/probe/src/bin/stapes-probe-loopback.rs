//! Phase 0, question 2: does process capture hear the game before or after the
//! session volume?
//!
//! Point it at a process that is playing a steady sound. It measures the
//! loudness at 0 dB, again at −12 dB, and restores the original volume. A
//! difference near 12 dB means the capture hears the game *after* the mixer
//! volume; near 0 dB means *before*.
//!
//! ```text
//! stapes-probe-loopback --pid 1234
//! ```

// A command-line tool talks to the user through the terminal.
#![allow(clippy::print_stdout)]

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use stapes_audio_win::{
    AudioSession, CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet, ProcessCapture,
    SessionWatcher,
};
use stapes_core::{Decibels, Lufs};
use stapes_loudness::{Format, LoudnessMeter};

const MEASURE_FOR: Duration = Duration::from_secs(4);
const TEST_GAIN: Decibels = Decibels::new(-12.0);

fn main() -> ExitCode {
    let pid = std::env::args()
        .skip_while(|a| a != "--pid")
        .nth(1)
        .and_then(|p| p.parse::<u32>().ok());
    let Some(pid) = pid else {
        println!("uso: stapes-probe-loopback --pid <processo tocando um som contínuo>");
        return ExitCode::FAILURE;
    };
    match run(pid) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            println!("erro: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(pid: u32) -> Result<(), String> {
    let _com = Com::init_mta().map_err(|e| e.to_string())?;
    let watcher = SessionWatcher::start(|_, _| {}).map_err(|e| e.to_string())?;
    let session = watcher
        .existing_sessions()
        .into_iter()
        .find(|s| s.process_id() == pid)
        .ok_or_else(|| format!("o processo {pid} não tem sessão de áudio aberta"))?;
    let original = session.amplitude().map_err(|e| e.to_string())?;

    let result = compare(pid, &session);
    let _ = session.set_amplitude(original);
    let (unity, cut) = result?;

    let difference = (unity - cut).get();
    println!("Loudness a 0 dB:   {unity}");
    println!("Loudness a {TEST_GAIN}: {cut}");
    println!("Diferença: {difference:.1} dB");
    if (difference - TEST_GAIN.get().abs()).abs() < 1.5 {
        println!("Resposta: a captura ouve o jogo DEPOIS do volume da sessão.");
    } else if difference.abs() < 1.5 {
        println!("Resposta: a captura ouve o jogo ANTES do volume da sessão.");
    } else {
        println!("Resposta inconclusiva: o som de teste não está estável o bastante.");
    }
    Ok(())
}

fn compare(pid: u32, session: &AudioSession) -> Result<(Lufs, Lufs), String> {
    session
        .set_gain(Decibels::ZERO)
        .map_err(|e| e.to_string())?;
    let unity = measure(pid)?;
    session.set_gain(TEST_GAIN).map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(300));
    let cut = measure(pid)?;
    Ok((unity, cut))
}

fn measure(pid: u32) -> Result<Lufs, String> {
    let capture = ProcessCapture::start(pid).map_err(|e| e.to_string())?;
    let format = Format {
        channels: CAPTURE_CHANNELS,
        sample_rate: CAPTURE_SAMPLE_RATE,
    };
    let mut meter = LoudnessMeter::new(format).map_err(|e| e.to_string())?;
    let mut failure = None;
    while meter.heard() < MEASURE_FOR {
        capture
            .drain(|packet| {
                let pushed = match packet {
                    Packet::Samples(samples) => meter.push(samples),
                    Packet::Silence(frames) => meter.push_silence(frames),
                };
                if let Err(e) = pushed {
                    failure = Some(e.to_string());
                }
            })
            .map_err(|e| e.to_string())?;
        if let Some(e) = failure.take() {
            return Err(e);
        }
        thread::sleep(Duration::from_millis(20));
    }
    meter
        .integrated()
        .ok_or_else(|| "nenhum som captado".to_owned())
}
