//! Capturing one process's audio, and nothing else (process loopback).

use core::mem::{ManuallyDrop, size_of};
use core::ptr;
use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    ActivateAudioInterfaceAsync, IAudioCaptureClient, IAudioClient,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX,
};
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Variant::VT_BLOB;
use windows_core::{HRESULT, IUnknown, Interface};

use crate::activation::completion_handler;
use crate::error::{AudioError, Context};

/// `WAVE_FORMAT_IEEE_FLOAT` from `mmreg.h`.
const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
/// How long Windows may take to hand over the loopback client.
const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(5);
/// Capture buffer length, in 100-nanosecond units (200 ms).
const BUFFER_DURATION: i64 = 2_000_000;

/// Channels in every captured frame. Windows converts the game's own format to this.
pub const CAPTURE_CHANNELS: u16 = 2;
/// Sample rate of every captured frame.
pub const CAPTURE_SAMPLE_RATE: u32 = 48_000;

/// A batch of captured audio.
#[derive(Debug)]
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
pub struct ProcessCapture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
}

// SAFETY: created and used only on threads that joined the COM multithreaded apartment; MTA
// interface pointers may be called from any MTA thread.
unsafe impl Send for ProcessCapture {}

impl ProcessCapture {
    /// Starts capturing the audio of `process_id` and its child processes.
    ///
    /// # Errors
    ///
    /// Fails on Windows versions without process loopback (before Windows 10
    /// build 20348), or if the activation does not finish in time.
    pub fn start(process_id: u32) -> Result<Self, AudioError> {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: process_id,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        // ManuallyDrop: windows-rs drops a PROPVARIANT with PropVariantClear, which would hand
        // the blob pointer (our stack `params`) to CoTaskMemFree and corrupt the heap.
        let variant = ManuallyDrop::new(PROPVARIANT {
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
                            pBlobData: (&raw mut params).cast::<u8>(),
                        },
                    },
                }),
            },
        });

        let (done_tx, done_rx) = mpsc::sync_channel(1);
        let handler = completion_handler(done_tx);
        // SAFETY: `variant` points at `params`; both live until after the activation completes
        // (we wait for it below). The interface id matches the interface we ask for.
        let operation = unsafe {
            ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IAudioClient::IID,
                Some(&raw const *variant),
                &handler,
            )
        }
        .context("ActivateAudioInterfaceAsync")?;
        done_rx
            .recv_timeout(ACTIVATION_TIMEOUT)
            .map_err(|_| AudioError::Timeout {
                call: "ActivateAudioInterfaceAsync",
            })?;

        let mut activation = HRESULT(0);
        let mut activated: Option<IUnknown> = None;
        // SAFETY: the operation completed (signaled above); both out-pointers are valid locals.
        unsafe { operation.GetActivateResult(&raw mut activation, &raw mut activated) }
            .context("IActivateAudioInterfaceAsyncOperation::GetActivateResult")?;
        activation.ok().context("process loopback activation")?;
        let client: IAudioClient = activated
            .ok_or(AudioError::Missing {
                what: "activated audio client",
            })?
            .cast()
            .context("QueryInterface(IAudioClient)")?;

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
        // SAFETY: the client was initialized above.
        let capture: IAudioCaptureClient = unsafe { client.GetService() }
            .context("IAudioClient::GetService(IAudioCaptureClient)")?;
        // SAFETY: the client was initialized above.
        unsafe { client.Start() }.context("IAudioClient::Start")?;
        Ok(Self { client, capture })
    }

    /// Hands every packet captured since the last call to `sink`, oldest first.
    ///
    /// Call it at least every 100 ms: the capture buffer holds 200 ms.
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
