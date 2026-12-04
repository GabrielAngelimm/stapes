//! Knowing when a session's volume changes, and who changed it.
//!
//! The glue that `#[implement]` generates trips two pedantic lints
//! (`ref_as_ptr`, `inline_always`). That code is windows-rs's, not ours, so the
//! lints are allowed for this module only.
#![allow(clippy::ref_as_ptr, clippy::inline_always)]

use windows::Win32::Media::Audio::{
    AudioSessionDisconnectReason, AudioSessionState, IAudioSessionControl2, IAudioSessionEvents,
    IAudioSessionEvents_Impl,
};
use windows_core::{BOOL, GUID, PCWSTR, implement};

use crate::error::{AudioError, Context};

/// Signs the changes Stapes makes: Windows hands the signature to whoever watches the session.
pub(crate) const STAPES: GUID = GUID::from_u128(0x5bd1_7c2e_0a4f_4c39_9d6b_57a9_e5c3_1f80);

/// Who changed a session's volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangedBy {
    /// A volume mixer, with the player behind it. Mixers sign their changes, to recognize
    /// them when Windows reports them back.
    Mixer,
    /// The app that owns the session: it sets its own volume and has no reason to sign.
    App,
}

impl ChangedBy {
    /// The author behind a signature, or `None` for Stapes' own changes.
    fn from_signature(signature: GUID) -> Option<Self> {
        match signature {
            STAPES => None,
            // What Windows reports for a change made without a signature.
            signature if signature == GUID::zeroed() => Some(Self::App),
            _ => Some(Self::Mixer),
        }
    }
}

/// A change to a session's volume that Stapes did not make.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumeChange {
    /// The new volume as the mixer shows it, from 0.0 to 1.0.
    pub amplitude: f32,
    /// Who made it.
    pub by: ChangedBy,
}

/// Reports a session's volume changes until it is dropped.
#[derive(Debug)]
pub struct VolumeWatch {
    control: IAudioSessionControl2,
    events: IAudioSessionEvents,
}

// SAFETY: created and dropped only on threads that joined the COM multithreaded apartment; MTA
// interface pointers may be called from any MTA thread.
unsafe impl Send for VolumeWatch {}

impl VolumeWatch {
    pub(crate) fn start(
        control: &IAudioSessionControl2,
        on_change: impl Fn(VolumeChange) + Send + Sync + 'static,
    ) -> Result<Self, AudioError> {
        let events: IAudioSessionEvents = SessionEvents {
            on_change: Box::new(on_change),
        }
        .into();
        // SAFETY: `control` and `events` are live; the registration is undone in Drop with the
        // same pair.
        unsafe { control.RegisterAudioSessionNotification(&events) }
            .context("IAudioSessionControl::RegisterAudioSessionNotification")?;
        Ok(Self {
            control: control.clone(),
            events,
        })
    }
}

impl Drop for VolumeWatch {
    fn drop(&mut self) {
        // SAFETY: undoes the registration made in `start` with the same live pair. An error
        // means the session is gone, which also ends the registration.
        let _ = unsafe {
            self.control
                .UnregisterAudioSessionNotification(&self.events)
        };
    }
}

#[implement(IAudioSessionEvents)]
struct SessionEvents {
    on_change: Box<dyn Fn(VolumeChange) + Send + Sync>,
}

impl IAudioSessionEvents_Impl for SessionEvents_Impl {
    fn OnSimpleVolumeChanged(
        &self,
        amplitude: f32,
        _muted: BOOL,
        signature: *const GUID,
    ) -> windows_core::Result<()> {
        // SAFETY: Windows passes either null or a GUID that is valid during the call.
        let signature = unsafe { signature.as_ref() }.copied().unwrap_or_default();
        if let Some(by) = ChangedBy::from_signature(signature) {
            (self.on_change)(VolumeChange { amplitude, by });
        }
        Ok(())
    }

    fn OnDisplayNameChanged(&self, _: &PCWSTR, _: *const GUID) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnIconPathChanged(&self, _: &PCWSTR, _: *const GUID) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnChannelVolumeChanged(
        &self,
        _: u32,
        _: *const f32,
        _: u32,
        _: *const GUID,
    ) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnGroupingParamChanged(&self, _: *const GUID, _: *const GUID) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnStateChanged(&self, _: AudioSessionState) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnSessionDisconnected(&self, _: AudioSessionDisconnectReason) -> windows_core::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signature_tells_who_changed_the_volume() {
        // What the Windows mixer signed with on one occasion; it is another one each time.
        let mixer = GUID::from_u128(0xc4fd_e550_7b52_42ed_9a70_da47_701f_39fb);
        assert_eq!(ChangedBy::from_signature(mixer), Some(ChangedBy::Mixer));
        assert_eq!(
            ChangedBy::from_signature(GUID::zeroed()),
            Some(ChangedBy::App)
        );
        assert_eq!(ChangedBy::from_signature(STAPES), None);
    }
}
