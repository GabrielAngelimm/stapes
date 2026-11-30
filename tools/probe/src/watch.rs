//! Applies the test gain to new sessions and watches for their first sound.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use stapes_audio_win::{AudioSession, Com, executable_path};
use stapes_core::{Decibels, ExecutableName};

/// Apps the probe never touches: chat, music and browsers the player is using, the Discord
/// overlay helpers that open sessions inside games, and Windows service hosts.
///
/// The real engine does the opposite: it only acts on executables a game catalog recognizes.
/// This deny list exists because the probe deliberately watches everything.
const IGNORED: &[&str] = &[
    "brave.exe",
    "chrome.exe",
    "claude.exe",
    "discord.exe",
    "discordhookhelper.exe",
    "discordhookhelper64.exe",
    "firefox.exe",
    "ms-teams.exe",
    "msedge.exe",
    "opera.exe",
    "slack.exe",
    "spotify.exe",
    "steamwebhelper.exe",
    "svchost.exe",
    "teams.exe",
    "whatsapp.exe",
];

/// Peak level treated as "the game made a sound" (about −80 dBFS).
const SOUND_THRESHOLD: f32 = 1e-4;
/// How long to wait for the first sound before calling a session silent.
const LISTEN_FOR: Duration = Duration::from_secs(30);
/// How often the peak meter is read while waiting.
const POLL_EVERY: Duration = Duration::from_millis(1);

/// A session the probe took over.
pub(crate) struct Opened {
    pub(crate) session: AudioSession,
    pub(crate) app: String,
    pub(crate) created_at: Instant,
    pub(crate) applied_at: Instant,
    pub(crate) original: Option<f32>,
    pub(crate) error: Option<String>,
}

/// A session the probe left alone.
pub(crate) struct Skipped {
    app: String,
    reason: &'static str,
}

/// What happened to one session.
pub(crate) struct Outcome {
    pub(crate) opened: Opened,
    pub(crate) first_sound_at: Option<Instant>,
}

impl Outcome {
    /// Whether the volume was in place before the first sound.
    pub(crate) fn protected(&self) -> Option<bool> {
        if self.opened.error.is_some() {
            return Some(false);
        }
        self.first_sound_at
            .map(|sound| self.opened.applied_at <= sound)
    }
}

/// Runs on the Windows notification thread: identify the app and set the volume, fast.
pub(crate) fn on_session_opened(
    session: AudioSession,
    created_at: Instant,
    gain: Decibels,
    own_pid: u32,
) -> Result<Opened, Skipped> {
    let pid = session.process_id();
    let app = executable_path(pid)
        .as_deref()
        .and_then(ExecutableName::from_path)
        .map_or_else(|| format!("pid {pid}"), |name| name.as_str().to_owned());

    if pid == 0 || pid == own_pid || session.is_system_sounds() {
        return Err(Skipped {
            app,
            reason: "sons do sistema",
        });
    }
    if IGNORED.contains(&app.as_str()) {
        return Err(Skipped {
            app,
            reason: "chat, música ou navegador",
        });
    }

    let original = session.amplitude().ok();
    let error = session.set_gain(gain).err().map(|e| e.to_string());
    let applied_at = Instant::now();
    Ok(Opened {
        session,
        app,
        created_at,
        applied_at,
        original,
        error,
    })
}

/// Background work: one listener thread per session the probe took over.
pub(crate) struct Watch {
    dispatcher: JoinHandle<Vec<JoinHandle<Outcome>>>,
    stop: Arc<AtomicBool>,
}

impl Watch {
    /// Starts handing each opened session to its own listener thread.
    pub(crate) fn spawn(events: Receiver<Result<Opened, Skipped>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let listeners_stop = Arc::clone(&stop);
        let dispatcher = thread::spawn(move || {
            let mut listeners = Vec::new();
            for event in events {
                match event {
                    Ok(opened) => {
                        announce(&opened);
                        let stop = Arc::clone(&listeners_stop);
                        listeners.push(thread::spawn(move || listen(opened, &stop)));
                    }
                    Err(skipped) => println!("· {} ignorado ({})", skipped.app, skipped.reason),
                }
            }
            listeners
        });
        Self { dispatcher, stop }
    }

    /// Stops listening, restores every volume the probe changed and returns what happened.
    pub(crate) fn finish(self) -> Vec<Outcome> {
        self.stop.store(true, Ordering::Relaxed);
        let listeners = self.dispatcher.join().unwrap_or_default();
        let outcomes: Vec<Outcome> = listeners
            .into_iter()
            .filter_map(|l| l.join().ok())
            .collect();
        let restored = outcomes
            .iter()
            .filter_map(|o| o.opened.original.map(|a| o.opened.session.set_amplitude(a)))
            .flatten()
            .count();
        println!("\n{restored} volume(s) restaurado(s) ao valor original.");
        outcomes
    }
}

fn announce(opened: &Opened) {
    let latency = opened.applied_at - opened.created_at;
    match &opened.error {
        None => println!(
            "▸ {} abriu áudio · volume aplicado em {}",
            opened.app,
            ms(latency)
        ),
        Some(error) => println!(
            "▸ {} abriu áudio · falha ao aplicar o volume: {error}",
            opened.app
        ),
    }
}

fn listen(opened: Opened, stop: &AtomicBool) -> Outcome {
    let first_sound_at = Com::init_mta().ok().and_then(|_com| {
        let deadline = opened.created_at + LISTEN_FOR;
        while Instant::now() < deadline && !stop.load(Ordering::Relaxed) {
            if opened
                .session
                .peak()
                .is_ok_and(|peak| peak > SOUND_THRESHOLD)
            {
                return Some(Instant::now());
            }
            thread::sleep(POLL_EVERY);
        }
        None
    });

    let outcome = Outcome {
        opened,
        first_sound_at,
    };
    let app = &outcome.opened.app;
    match (outcome.first_sound_at, outcome.protected()) {
        (Some(sound), Some(true)) => println!(
            "  ✓ {app}: primeiro som em {} · o volume chegou {} antes",
            ms(sound - outcome.opened.created_at),
            ms(sound - outcome.opened.applied_at),
        ),
        (Some(sound), _) => println!(
            "  ✗ {app}: primeiro som em {} · antes do volume",
            ms(sound - outcome.opened.created_at),
        ),
        (None, _) => println!("  · {app}: nenhum som em {} s", LISTEN_FOR.as_secs()),
    }
    outcome
}

/// A duration in milliseconds, pt-BR style: `0,21 ms`, `812 ms`.
pub(crate) fn ms(duration: Duration) -> String {
    let millis = duration.as_secs_f64() * 1000.0;
    let text = if millis < 10.0 {
        format!("{millis:.2}")
    } else {
        format!("{millis:.0}")
    };
    format!("{} ms", text.replace('.', ","))
}
