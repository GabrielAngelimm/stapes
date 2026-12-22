//! Being told when audio devices appear, disappear or change.
//!
//! A headset plugged in after the engine started, a Bluetooth speaker that
//! connects late at boot, a new default output: the session watcher only knows
//! the outputs that existed when it started, so the engine rebuilds it on
//! every change reported here.

use std::sync::Arc;

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eCapture,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows_core::{PCWSTR, implement};

use crate::error::{AudioError, Context};

type OnChange = Arc<dyn Fn() + Send + Sync>;

/// What lists the audio devices of this computer.
pub(crate) fn enumerator() -> Result<IMMDeviceEnumerator, AudioError> {
    // SAFETY: standard COM activation of the system device enumerator on an MTA thread.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
        .context("CoCreateInstance(MMDeviceEnumerator)")
}

/// Calls back whenever the set of audio devices or the default output changes. A microphone that
/// comes or goes counts too: telling it apart would cost a query each time.
///
/// The callback runs on a Windows thread and may fire several times for one
/// physical change (added, then state changed, then default changed): keep it
/// cheap and let the receiver debounce. Notifications stop on drop.
pub struct DeviceWatcher {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
}

impl DeviceWatcher {
    /// Starts listening for changes.
    ///
    /// # Errors
    ///
    /// Fails if the audio service is unavailable.
    pub fn start<F>(on_change: F) -> Result<Self, AudioError>
    where
        F: Fn() + Send + Sync + 'static,
    {
        let enumerator = enumerator()?;
        let on_change: OnChange = Arc::new(on_change);
        let client: IMMNotificationClient = DeviceEvents { on_change }.into();
        // SAFETY: both objects are live; the registration is undone in Drop with the same pair.
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }
            .context("IMMDeviceEnumerator::RegisterEndpointNotificationCallback")?;
        Ok(Self { enumerator, client })
    }
}

impl Drop for DeviceWatcher {
    fn drop(&mut self) {
        // SAFETY: undoes the registration made in `start`.
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.client)
        };
    }
}

#[implement(IMMNotificationClient)]
struct DeviceEvents {
    on_change: OnChange,
}

impl IMMNotificationClient_Impl for DeviceEvents_Impl {
    fn OnDeviceStateChanged(
        &self,
        _device: &PCWSTR,
        _state: DEVICE_STATE,
    ) -> windows_core::Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDeviceAdded(&self, _device: &PCWSTR) -> windows_core::Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDeviceRemoved(&self, _device: &PCWSTR) -> windows_core::Result<()> {
        (self.on_change)();
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        _role: ERole,
        _device: &PCWSTR,
    ) -> windows_core::Result<()> {
        if flow != eCapture {
            (self.on_change)();
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _device: &PCWSTR,
        _key: &PROPERTYKEY,
    ) -> windows_core::Result<()> {
        Ok(())
    }
}
