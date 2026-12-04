//! Windows audio adapter for Stapes.
//!
//! Wraps the WASAPI session APIs the Windows volume mixer itself uses: being
//! told when an app opens an audio session, reading and setting that
//! session's volume, reading its peak meter, and capturing one process's audio
//! to measure its loudness. Nothing here touches another
//! process's memory (see ADR 0008).
//!
//! All COM work happens on multithreaded-apartment (MTA) threads. Call
//! [`Com::init_mta`] on every thread that uses this crate.

mod activation;
mod capture;
mod com;
mod devices;
mod error;
mod notification;
mod process;
mod session;
mod volume;
mod watcher;

pub use capture::{CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Packet, ProcessCapture};
pub use com::Com;
pub use devices::DeviceWatcher;
pub use error::AudioError;
pub use process::executable_path;
pub use session::AudioSession;
pub use volume::{ChangedBy, VolumeChange, VolumeWatch};
pub use watcher::SessionWatcher;
