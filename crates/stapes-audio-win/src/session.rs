use stapes_core::Volume;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::{
    AudioSessionStateExpired, IAudioSessionControl, IAudioSessionControl2, ISimpleAudioVolume,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows_core::{Interface, PWSTR};

use crate::error::{AudioError, Context};
use crate::volume::{STAPES, VolumeChange, VolumeWatch};

/// One app's audio session in the Windows mixer: the same thing a slider in
/// the volume mixer controls.
#[derive(Debug)]
pub struct AudioSession {
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    process_id: u32,
    instance_id: String,
    volume_id: String,
}

// SAFETY: these objects live in the multithreaded apartment, where COM requires them to take
// calls from any thread, several at a time. The thread that drops the last one may have left
// the apartment by then, which is fine: the engine's main thread keeps it alive until the end.
unsafe impl Send for AudioSession {}
// SAFETY: as above.
unsafe impl Sync for AudioSession {}

impl AudioSession {
    /// Wraps the session control Windows handed over.
    pub(crate) fn from_control(control: &IAudioSessionControl) -> Result<Self, AudioError> {
        let control: IAudioSessionControl2 = control
            .cast()
            .context("QueryInterface(IAudioSessionControl2)")?;
        let volume: ISimpleAudioVolume = control
            .cast()
            .context("QueryInterface(ISimpleAudioVolume)")?;
        // SAFETY: `control` is a live session control obtained above.
        let process_id =
            unsafe { control.GetProcessId() }.context("IAudioSessionControl2::GetProcessId")?;
        // SAFETY: `control` is live, and the string is handed over to `take_string` at once.
        let instance_id = unsafe {
            control
                .GetSessionInstanceIdentifier()
                .map(|s| take_string(s))
        }
        .context("IAudioSessionControl2::GetSessionInstanceIdentifier")?;
        // SAFETY: as above.
        let volume_id = unsafe { control.GetSessionIdentifier().map(|s| take_string(s)) }
            .context("IAudioSessionControl2::GetSessionIdentifier")?;
        Ok(Self {
            control,
            volume,
            process_id,
            instance_id,
            volume_id: volume_id.to_lowercase(),
        })
    }

    /// Identifies this session uniquely among all open sessions, across devices.
    #[must_use]
    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    /// Names the volume Windows keeps for this session between openings: one for each app,
    /// kind of session (a game may have another for voice chat) and output. In lowercase: it
    /// has the path of the app, however it was written when it started.
    #[must_use]
    pub fn volume_id(&self) -> &str {
        &self.volume_id
    }

    /// The process that owns the session.
    #[must_use]
    pub const fn process_id(&self) -> u32 {
        self.process_id
    }

    /// Whether this is the Windows "System Sounds" session, which Stapes never touches.
    #[must_use]
    pub fn is_system_sounds(&self) -> bool {
        // SAFETY: `control` is a live session control.
        let answer = unsafe { self.control.IsSystemSoundsSession() };
        answer == S_OK
    }

    /// Whether the app closed the session for good (it exited or released audio).
    ///
    /// A session that cannot be queried any more is treated as expired.
    #[must_use]
    pub fn is_expired(&self) -> bool {
        // SAFETY: `control` is a live session control.
        match unsafe { self.control.GetState() } {
            Ok(state) => state == AudioSessionStateExpired,
            Err(_) => true,
        }
    }

    /// The session's volume in the mixer.
    ///
    /// # Errors
    ///
    /// Fails if the session was closed.
    pub fn volume(&self) -> Result<Volume, AudioError> {
        // SAFETY: `volume` is a live ISimpleAudioVolume.
        unsafe { self.volume.GetMasterVolume() }
            .map(Volume::new)
            .context("ISimpleAudioVolume::GetMasterVolume")
    }

    /// Moves the session's slider in the mixer.
    ///
    /// # Errors
    ///
    /// Fails if the session was closed.
    pub fn set_volume(&self, volume: Volume) -> Result<(), AudioError> {
        let signature = STAPES;
        // SAFETY: `volume` is a live ISimpleAudioVolume and the signature outlives the call.
        unsafe {
            self.volume
                .SetMasterVolume(volume.get(), &raw const signature)
        }
        .context("ISimpleAudioVolume::SetMasterVolume")
    }

    /// Calls `on_change` at once, on a Windows thread, each time someone other than Stapes
    /// changes this session's volume. It must not block.
    ///
    /// # Errors
    ///
    /// Fails if the session was closed.
    pub fn watch_volume(
        &self,
        on_change: impl Fn(VolumeChange) + Send + Sync + 'static,
    ) -> Result<VolumeWatch, AudioError> {
        VolumeWatch::start(&self.control, on_change)
    }
}

/// Copies a string Windows allocated and frees it.
///
/// # Safety
///
/// `raw` must come from an API that hands over a null-terminated string allocated with the COM
/// task allocator, and must not be used afterwards.
unsafe fn take_string(raw: PWSTR) -> String {
    // SAFETY: the caller guarantees a live, null-terminated string this function may free.
    unsafe {
        let text = raw.to_string().unwrap_or_default();
        CoTaskMemFree(Some(raw.0.cast_const().cast()));
        text
    }
}
