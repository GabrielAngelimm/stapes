//! The COM object Windows calls when an app opens an audio session.
//!
//! The glue that `#[implement]` generates trips two pedantic lints
//! (`ref_as_ptr`, `inline_always`). That code is windows-rs's, not ours, so the
//! lints are allowed for this module only.
#![allow(clippy::ref_as_ptr, clippy::inline_always)]

use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Media::Audio::{
    IAudioSessionControl, IAudioSessionNotification, IAudioSessionNotification_Impl,
};
use windows_core::{Ref, implement};

use crate::session::AudioSession;

/// The caller's handler for a newly opened session.
pub(crate) type OnOpened = Arc<dyn Fn(AudioSession, Instant) + Send + Sync>;

/// Creates a notification object that forwards new sessions to `on_opened`.
pub(crate) fn session_notification(on_opened: OnOpened) -> IAudioSessionNotification {
    SessionNotification { on_opened }.into()
}

#[implement(IAudioSessionNotification)]
struct SessionNotification {
    on_opened: OnOpened,
}

impl IAudioSessionNotification_Impl for SessionNotification_Impl {
    fn OnSessionCreated(
        &self,
        new_session: Ref<'_, IAudioSessionControl>,
    ) -> windows_core::Result<()> {
        let created_at = Instant::now();
        let control = new_session.ok()?;
        // A session that cannot be wrapped (closed already, odd driver) is simply not reported.
        if let Ok(session) = AudioSession::from_control(control) {
            (self.on_opened)(session, created_at);
        }
        Ok(())
    }
}
