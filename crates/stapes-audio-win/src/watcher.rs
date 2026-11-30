use std::time::Instant;

use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IAudioSessionManager2, IAudioSessionNotification, IMMDeviceEnumerator,
    MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

use crate::error::{AudioError, Context};
use crate::notification::{OnOpened, session_notification};
use crate::session::AudioSession;

/// Tells the caller, as early as Windows allows, that an app opened an audio session.
///
/// Watches every active output device. The callback runs on a Windows-owned
/// MTA thread the moment the session is created, usually before the app
/// plays its first sound: do the time-critical work (setting the volume)
/// right there, and hand anything slow to another thread.
///
/// Notifications stop when the watcher is dropped.
pub struct SessionWatcher {
    registrations: Vec<(IAudioSessionManager2, IAudioSessionNotification)>,
}

impl SessionWatcher {
    /// Starts watching all active output devices.
    ///
    /// # Errors
    ///
    /// Fails if the audio service is unavailable or a device refuses
    /// registration.
    pub fn start<F>(on_opened: F) -> Result<Self, AudioError>
    where
        F: Fn(AudioSession, Instant) + Send + Sync + 'static,
    {
        let on_opened: OnOpened = std::sync::Arc::new(on_opened);

        // SAFETY: standard COM activation of the system device enumerator on an MTA thread.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .context("CoCreateInstance(MMDeviceEnumerator)")?;
        // SAFETY: `enumerator` is live; the flags select active output devices.
        let devices = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }
            .context("IMMDeviceEnumerator::EnumAudioEndpoints")?;
        // SAFETY: `devices` is a live collection.
        let count = unsafe { devices.GetCount() }.context("IMMDeviceCollection::GetCount")?;

        let mut registrations = Vec::new();
        for index in 0..count {
            // SAFETY: `index` is below the collection's count.
            let device = unsafe { devices.Item(index) }.context("IMMDeviceCollection::Item")?;
            // SAFETY: `device` is live; no activation parameters are needed for this interface.
            let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }
                .context("IMMDevice::Activate(IAudioSessionManager2)")?;
            // Windows only delivers session notifications after the session list was
            // enumerated once on this manager (documented behavior of IAudioSessionManager2).
            // SAFETY: `manager` is live.
            let _ = unsafe { manager.GetSessionEnumerator() }
                .context("IAudioSessionManager2::GetSessionEnumerator")?;

            let notification = session_notification(std::sync::Arc::clone(&on_opened));
            // SAFETY: `manager` and `notification` are live; the registration is undone in Drop
            // with the same pair.
            unsafe { manager.RegisterSessionNotification(&notification) }
                .context("IAudioSessionManager2::RegisterSessionNotification")?;
            registrations.push((manager, notification));
        }
        Ok(Self { registrations })
    }

    /// How many output devices are being watched.
    #[must_use]
    pub fn device_count(&self) -> usize {
        self.registrations.len()
    }

    /// Sessions that were already open when watching started, on every watched device.
    ///
    /// The engine uses this after a restart to take back control of games that kept
    /// running. Sessions that cannot be read are skipped.
    #[must_use]
    pub fn existing_sessions(&self) -> Vec<AudioSession> {
        let mut sessions = Vec::new();
        for (manager, _) in &self.registrations {
            // SAFETY: `manager` is a live session manager.
            let Ok(list) = (unsafe { manager.GetSessionEnumerator() }) else {
                continue;
            };
            // SAFETY: `list` is a live session enumerator.
            let count = unsafe { list.GetCount() }.unwrap_or(0);
            for index in 0..count {
                // SAFETY: `index` is below the enumerator's count.
                let control = unsafe { list.GetSession(index) };
                if let Ok(session) = control.and_then(|c| {
                    AudioSession::from_control(&c).map_err(|_| windows_core::Error::empty())
                }) {
                    sessions.push(session);
                }
            }
        }
        sessions
    }
}

impl Drop for SessionWatcher {
    fn drop(&mut self) {
        for (manager, notification) in &self.registrations {
            // SAFETY: undoes a registration made in `start` with the same live pair. Errors are
            // ignored: the device may already be gone, which also ends the registration.
            let _ = unsafe { manager.UnregisterSessionNotification(notification) };
        }
    }
}
