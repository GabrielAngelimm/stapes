use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IAudioSessionControl, IAudioSessionManager2, IAudioSessionNotification,
    IAudioSessionNotification_Impl, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows_core::{Ref, implement};

use crate::error::{AudioError, Context};
use crate::session::AudioSession;

/// Takes a session and the moment Windows reported it.
type OnOpened = Arc<dyn Fn(Result<AudioSession, AudioError>, Instant) + Send + Sync>;

/// Tells the caller, as early as Windows allows, that an app opened an audio session.
///
/// Watches every active output device. The callback runs on a Windows-owned
/// MTA thread the moment the session is created, usually before the app
/// plays its first sound: do the time-critical work (setting the volume)
/// right there, and hand anything slow to another thread. It gets an error for
/// a session that cannot be read.
///
/// Notifications stop when the watcher is dropped.
pub struct SessionWatcher {
    outputs: Vec<WatchedOutput>,
    refusals: Vec<AudioError>,
}

impl SessionWatcher {
    /// Starts watching the active output devices. One that refuses does not stop the others:
    /// it is among the [refusals](Self::take_refusals).
    ///
    /// # Errors
    ///
    /// Fails if the audio service is unavailable.
    pub fn start<F>(on_opened: F) -> Result<Self, AudioError>
    where
        F: Fn(Result<AudioSession, AudioError>, Instant) + Send + Sync + 'static,
    {
        let on_opened: OnOpened = Arc::new(on_opened);
        // SAFETY: standard COM activation of the system device enumerator on an MTA thread.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .context("CoCreateInstance(MMDeviceEnumerator)")?;
        // SAFETY: `enumerator` is live; the flags select active output devices.
        let devices = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }
            .context("IMMDeviceEnumerator::EnumAudioEndpoints")?;
        // SAFETY: `devices` is a live collection.
        let count = unsafe { devices.GetCount() }.context("IMMDeviceCollection::GetCount")?;

        let mut watcher = Self {
            outputs: Vec::new(),
            refusals: Vec::new(),
        };
        for index in 0..count {
            // SAFETY: `index` is below the collection's count.
            let device = unsafe { devices.Item(index) }.context("IMMDeviceCollection::Item");
            match device.and_then(|device| WatchedOutput::new(&device, Arc::clone(&on_opened))) {
                Ok(output) => watcher.outputs.push(output),
                Err(refusal) => watcher.refusals.push(refusal),
            }
        }
        Ok(watcher)
    }

    /// How many output devices are being watched.
    #[must_use]
    pub fn device_count(&self) -> usize {
        self.outputs.len()
    }

    /// Why each output that could not be watched refused. Tells it once.
    #[must_use]
    pub fn take_refusals(&mut self) -> Vec<AudioError> {
        std::mem::take(&mut self.refusals)
    }

    /// The sessions that were already open when watching started, on every watched device.
    ///
    /// The engine uses this after a restart to take back control of games that kept running.
    #[must_use]
    pub fn existing_sessions(&self) -> Vec<Result<AudioSession, AudioError>> {
        let mut sessions = Vec::new();
        for output in &self.outputs {
            if let Err(error) = output.list_sessions(&mut sessions) {
                sessions.push(Err(error));
            }
        }
        sessions
    }
}

/// One output device whose new sessions are reported until it is dropped.
struct WatchedOutput {
    manager: IAudioSessionManager2,
    notification: IAudioSessionNotification,
}

impl WatchedOutput {
    fn new(device: &IMMDevice, on_opened: OnOpened) -> Result<Self, AudioError> {
        // SAFETY: `device` is live; no activation parameters are needed for this interface.
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None) }
            .context("IMMDevice::Activate(IAudioSessionManager2)")?;
        // Windows only delivers notifications once the sessions were listed on this manager
        // (documented behavior of IAudioSessionManager2).
        // SAFETY: `manager` is live.
        let _ = unsafe { manager.GetSessionEnumerator() }
            .context("IAudioSessionManager2::GetSessionEnumerator")?;
        let notification = SessionNotification { on_opened }.into();
        // SAFETY: both are live; Drop undoes the registration with the same pair.
        unsafe { manager.RegisterSessionNotification(&notification) }
            .context("IAudioSessionManager2::RegisterSessionNotification")?;
        Ok(Self {
            manager,
            notification,
        })
    }

    /// Adds the sessions open on this output to `sessions`.
    fn list_sessions(
        &self,
        sessions: &mut Vec<Result<AudioSession, AudioError>>,
    ) -> Result<(), AudioError> {
        // SAFETY: `manager` is a live session manager.
        let list = unsafe { self.manager.GetSessionEnumerator() }
            .context("IAudioSessionManager2::GetSessionEnumerator")?;
        // SAFETY: `list` is a live session enumerator.
        let count = unsafe { list.GetCount() }.context("IAudioSessionEnumerator::GetCount")?;
        sessions.extend((0..count).map(|index| {
            // SAFETY: `index` is below the enumerator's count.
            unsafe { list.GetSession(index) }
                .context("IAudioSessionEnumerator::GetSession")
                .and_then(|control| AudioSession::from_control(&control))
        }));
        Ok(())
    }
}

impl Drop for WatchedOutput {
    fn drop(&mut self) {
        // SAFETY: undoes the registration made in `new` with the same live pair. An error means
        // the device is gone, which also ends the registration.
        let _ = unsafe {
            self.manager
                .UnregisterSessionNotification(&self.notification)
        };
    }
}

/// The object Windows calls when an app opens an audio session.
#[implement(IAudioSessionNotification)]
struct SessionNotification {
    on_opened: OnOpened,
}

impl IAudioSessionNotification_Impl for SessionNotification_Impl {
    fn OnSessionCreated(&self, session: Ref<'_, IAudioSessionControl>) -> windows_core::Result<()> {
        let created_at = Instant::now();
        let session = AudioSession::from_control(session.ok()?);
        (self.on_opened)(session, created_at);
        Ok(())
    }
}
