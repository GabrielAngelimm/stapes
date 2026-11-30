//! The COM object Windows calls when an asynchronous audio activation finishes.
//!
//! The glue that `#[implement]` generates trips two pedantic lints
//! (`ref_as_ptr`, `inline_always`). That code is windows-rs's, not ours, so the
//! lints are allowed for this module only.
#![allow(clippy::ref_as_ptr, clippy::inline_always)]

use std::sync::mpsc::SyncSender;

use windows::Win32::Media::Audio::{
    IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
    IActivateAudioInterfaceCompletionHandler_Impl,
};
use windows_core::{Ref, implement};

/// Creates a handler that signals `done` once Windows finishes the activation.
pub(crate) fn completion_handler(done: SyncSender<()>) -> IActivateAudioInterfaceCompletionHandler {
    ActivationDone { done }.into()
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivationDone {
    done: SyncSender<()>,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationDone_Impl {
    fn ActivateCompleted(
        &self,
        _operation: Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows_core::Result<()> {
        // The waiting side may have given up already; that is not an error for Windows.
        let _ = self.done.try_send(());
        Ok(())
    }
}
