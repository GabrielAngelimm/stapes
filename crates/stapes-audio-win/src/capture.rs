//! Capturing one process's audio, and nothing else (process loopback).

use core::mem::{ManuallyDrop, size_of};
use core::ptr;
use std::sync::mpsc::{self, SyncSender};
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SESSIONFLAGS_DISPLAY_HIDE, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, IAudioSessionManager,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{BLOB, CLSCTX_ALL};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows_core::{HRESULT, IUnknown, Interface, Owned, Ref, implement};

use crate::devices;
use crate::error::{AudioError, Context};

/// `WAVE_FORMAT_IEEE_FLOAT` from `mmreg.h`.
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
/// How long Windows may take to hand over the loopback client.
const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(5);
/// How much of the game Windows is asked to keep, in 100-nanosecond units (200 ms). For a process
/// it keeps 30 ms at most, whatever is asked, in packets of 10 ms. So the capture is read each time
/// Windows says a packet is ready.
const BUFFER_DURATION: i64 = 2_000_000;

/// Channels in every captured frame. Windows converts the game's own format to this.
pub const CAPTURE_CHANNELS: u16 = 2;
/// Sample rate of every captured frame.
pub const CAPTURE_SAMPLE_RATE: u32 = 48_000;

/// A batch of captured audio.
#[derive(Debug, Clone, Copy)]
pub enum Packet<'a> {
    /// Interleaved stereo `f32` samples, full scale at ±1.0.
    Samples(&'a [f32]),
    /// This many frames of silence (Windows sends no data for them).
    Silence(usize),
}

/// A live capture of one process's audio, including the processes it started.
///
/// Uses the same mechanism as recording apps that capture a single game. The
/// game itself is not touched.
///
/// It hears the game after its volume in the mixer. Windows Server 2022 lets a process have only
/// one capture of a game open: a second one fails with `E_UNEXPECTED` until the first is dropped.
pub struct ProcessCapture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    /// Set by Windows each time a packet is ready. Declared last, to be closed after the client.
    ready: Owned<HANDLE>,
}

impl ProcessCapture {
    /// Starts capturing the audio of `process_id` and its child processes.
    ///
    /// # Errors
    ///
    /// Fails on Windows versions without process loopback, or if the activation does not finish
    /// in time.
    pub fn start(process_id: u32) -> Result<Self, AudioError> {
        prepare_own_session()?;
        let client = activate(process_id)?;
        // Process loopback cannot report a mix format; ask for one and let Windows convert.
        let block_align = CAPTURE_CHANNELS * 4;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_IEEE_FLOAT,
            nChannels: CAPTURE_CHANNELS,
            nSamplesPerSec: CAPTURE_SAMPLE_RATE,
            nAvgBytesPerSec: CAPTURE_SAMPLE_RATE * u32::from(block_align),
            nBlockAlign: block_align,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: `format` is a complete WAVEFORMATEX that outlives the call.
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                BUFFER_DURATION,
                0,
                &raw const format,
                None,
            )
        }
        .context("IAudioClient::Initialize")?;
        // SAFETY: a plain auto-reset event, with no name and no security attributes.
        let event = unsafe { CreateEventW(None, false, false, None) }.context("CreateEventW")?;
        // SAFETY: the event was just created, and only the capture closes it.
        let ready = unsafe { Owned::new(event) };
        // SAFETY: the client was initialized for events, and is let go of before the event.
        unsafe { client.SetEventHandle(*ready) }.context("IAudioClient::SetEventHandle")?;
        // SAFETY: the client was initialized above.
        let capture: IAudioCaptureClient = unsafe { client.GetService() }
            .context("IAudioClient::GetService(IAudioCaptureClient)")?;
        // SAFETY: the client was initialized above.
        unsafe { client.Start() }.context("IAudioClient::Start")?;
        Ok(Self {
            client,
            capture,
            ready,
        })
    }

    /// Waits until Windows has a new packet of the game's audio, for `time` at most.
    pub fn wait(&self, time: Duration) {
        // Windows counts whole milliseconds. Rounded down, the last one would not wait at all.
        let millis = u32::try_from(time.as_nanos().div_ceil(1_000_000)).unwrap_or(u32::MAX);
        // SAFETY: the event is open for as long as the capture.
        unsafe { WaitForSingleObject(*self.ready, millis) };
    }

    /// Hands every packet captured since the last call to `sink`, oldest first.
    ///
    /// Windows keeps only the last 30 ms, so call it each time [`wait`](Self::wait) returns.
    ///
    /// # Errors
    ///
    /// Fails if the capture stopped (the device was removed, for example).
    pub fn drain(&self, mut sink: impl FnMut(Packet<'_>)) -> Result<(), AudioError> {
        loop {
            // SAFETY: `capture` is a live capture client of a started stream.
            let pending = unsafe { self.capture.GetNextPacketSize() }
                .context("IAudioCaptureClient::GetNextPacketSize")?;
            if pending == 0 {
                return Ok(());
            }
            let mut data = ptr::null_mut();
            let mut frames = 0_u32;
            let mut flags = 0_u32;
            // SAFETY: out-pointers are valid locals; the buffer is released below.
            unsafe {
                self.capture
                    .GetBuffer(&raw mut data, &raw mut frames, &raw mut flags, None, None)
            }
            .context("IAudioCaptureClient::GetBuffer")?;

            let frame_count = usize::try_from(frames).unwrap_or(0);
            let silent = flags & u32::try_from(AUDCLNT_BUFFERFLAGS_SILENT.0).unwrap_or(0) != 0;
            if silent || data.is_null() {
                sink(Packet::Silence(frame_count));
            } else {
                // The stream format is 32-bit float, so the buffer Windows hands back is f32
                // aligned and holds `frames * CAPTURE_CHANNELS` samples.
                #[allow(clippy::cast_ptr_alignment)]
                let samples = data.cast::<f32>().cast_const();
                // SAFETY: see above; the slice is only used before ReleaseBuffer.
                let samples = unsafe {
                    core::slice::from_raw_parts(
                        samples,
                        frame_count * usize::from(CAPTURE_CHANNELS),
                    )
                };
                sink(Packet::Samples(samples));
            }
            // SAFETY: releases exactly the frames obtained from the matching GetBuffer.
            unsafe { self.capture.ReleaseBuffer(frames) }
                .context("IAudioCaptureClient::ReleaseBuffer")?;
        }
    }
}

impl Drop for ProcessCapture {
    fn drop(&mut self) {
        // SAFETY: stops the stream started in `start`; an error only means it already stopped.
        let _ = unsafe { self.client.Stop() };
    }
}

/// Prepares the session this process has in the mixer, which its captures belong to. It stays out
/// of sight, because Stapes plays nothing, and at full volume, because what a capture hears goes
/// through that volume too.
///
/// This has to come before the capture: its client refuses to be hidden, and does not hand over
/// the volume.
fn prepare_own_session() -> Result<(), AudioError> {
    // SAFETY: the enumerator is live.
    let output = unsafe { devices::enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole) }
        .context("IMMDeviceEnumerator::GetDefaultAudioEndpoint")?;
    // SAFETY: `output` is live; no activation parameters are needed for this interface.
    let manager: IAudioSessionManager = unsafe { output.Activate(CLSCTX_ALL, None) }
        .context("IMMDevice::Activate(IAudioSessionManager)")?;
    // SAFETY: `manager` is live. Without a GUID this is the session captures go to.
    let volume = unsafe { manager.GetSimpleAudioVolume(None, AUDCLNT_SESSIONFLAGS_DISPLAY_HIDE) }
        .context("IAudioSessionManager::GetSimpleAudioVolume")?;
    // SAFETY: `volume` is live, and a null signature is allowed.
    unsafe { volume.SetMasterVolume(1.0, ptr::null()) }
        .context("ISimpleAudioVolume::SetMasterVolume")?;
    // SAFETY: as above.
    unsafe { volume.SetMute(false, ptr::null()) }.context("ISimpleAudioVolume::SetMute")
}

/// Asks Windows for a client that hears only `process_id` and its child processes.
fn activate(process_id: u32) -> Result<IAudioClient, AudioError> {
    // Windows reads the parameters on its own time, so they live on the heap: an activation that
    // never finishes leaves them behind instead of pointing at a stack frame that is gone.
    let mut params = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process_id,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    });
    // ManuallyDrop: windows-rs drops a PROPVARIANT with PropVariantClear, which would hand the
    // blob pointer (our `params`) to CoTaskMemFree and corrupt the heap.
    let variant = Box::new(ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: u32::try_from(size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>())
                            .unwrap_or(u32::MAX),
                        pBlobData: (&raw mut *params).cast::<u8>(),
                    },
                },
            }),
        },
    }));

    let (done, finished) = mpsc::sync_channel(1);
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationDone { done }.into();
    // SAFETY: `variant` points at `params`, and both outlive the activation: they are dropped
    // only once it finished, and leaked below if it never does. The interface id matches the
    // interface asked for.
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const **variant),
            &handler,
        )
    }
    .context("ActivateAudioInterfaceAsync")?;
    if finished.recv_timeout(ACTIVATION_TIMEOUT).is_err() {
        Box::leak(params);
        Box::leak(variant);
        return Err(AudioError::Timeout {
            call: "ActivateAudioInterfaceAsync",
        });
    }

    let mut activation = HRESULT(0);
    let mut activated: Option<IUnknown> = None;
    // SAFETY: the operation finished; both out-pointers are valid locals.
    unsafe { operation.GetActivateResult(&raw mut activation, &raw mut activated) }
        .context("IActivateAudioInterfaceAsyncOperation::GetActivateResult")?;
    activation.ok().context("process loopback activation")?;
    activated
        .ok_or(AudioError::Missing {
            what: "activated audio client",
        })?
        .cast()
        .context("QueryInterface(IAudioClient)")
}

/// The object Windows calls when the activation finishes.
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
