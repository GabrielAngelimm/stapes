//! Does process capture hear a program before or after its volume in the Windows mixer?
//!
//! Measuring a game depends on the answer, so it is checked here on a real output:
//! `cargo test -p stapes-audio-win -- --ignored`.
//!
//! Nobody hears it. The program listened to is this test, playing a 20 Hz tone 60 dB below
//! full scale with its volume in the mixer at 1% or less.

use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use stapes_audio_win::{CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com, Packet, ProcessCapture};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

const TONE_HZ: f32 = 20.0;
/// −60 dBFS.
const TONE_PEAK: f32 = 1e-3;
/// How long each volume plays before it is listened to, and for how long it is.
const SETTLE_FOR: Duration = Duration::from_millis(600);
const LISTEN_FOR: Duration = Duration::from_secs(1);

/// The tone, playing on the default output.
struct Tone {
    client: IAudioClient,
    render: IAudioRenderClient,
    volume: ISimpleAudioVolume,
    buffer: u32,
    played: u32,
}

impl Tone {
    /// Opens the stream, and starts it only once its volume in the mixer is `volume`.
    fn start(volume: f32) -> windows_core::Result<Self> {
        let block = CAPTURE_CHANNELS * 4;
        let format = WAVEFORMATEX {
            wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
            nChannels: CAPTURE_CHANNELS,
            nSamplesPerSec: CAPTURE_SAMPLE_RATE,
            nAvgBytesPerSec: CAPTURE_SAMPLE_RATE * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: standard WASAPI calls on an MTA thread, in the documented order, on objects
        // each call before returned alive. `format` outlives `Initialize`.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let output = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                2_000_000,
                0,
                &raw const format,
                None,
            )?;
            let mixer: ISimpleAudioVolume = client.GetService()?;
            mixer.SetMasterVolume(volume, core::ptr::null())?;
            let mut tone = Self {
                render: client.GetService()?,
                buffer: client.GetBufferSize()?,
                volume: mixer,
                client,
                played: 0,
            };
            tone.fill()?;
            tone.client.Start()?;
            Ok(tone)
        }
    }

    fn set_volume(&self, volume: f32) -> windows_core::Result<()> {
        // SAFETY: the interface is alive, and a null signature is allowed.
        unsafe { self.volume.SetMasterVolume(volume, core::ptr::null()) }
    }

    /// Writes the tone into the free part of the buffer.
    // Phases and frame counts are small numbers, exact as f32 for the seconds this plays.
    #[allow(clippy::cast_precision_loss, clippy::cast_ptr_alignment)]
    fn fill(&mut self) -> windows_core::Result<()> {
        // SAFETY: the buffer holds `free` frames of two f32 channels, as asked in `Initialize`,
        // and is written only between GetBuffer and ReleaseBuffer.
        unsafe {
            let free = self.buffer - self.client.GetCurrentPadding()?;
            let samples = self.render.GetBuffer(free)?.cast::<f32>();
            for frame in 0..free {
                let time = (self.played + frame) as f32 / CAPTURE_SAMPLE_RATE as f32;
                let value = TONE_PEAK * (core::f32::consts::TAU * TONE_HZ * time).sin();
                samples.add(frame as usize * 2).write(value);
                samples.add(frame as usize * 2 + 1).write(value);
            }
            self.render.ReleaseBuffer(free, 0)?;
            self.played += free;
        }
        Ok(())
    }
}

/// Keeps the tone playing for `time`, and returns the highest sample the capture heard.
fn peak_heard(
    tone: &mut Tone,
    capture: &ProcessCapture,
    time: Duration,
) -> Result<f32, Box<dyn Error>> {
    let mut peak = 0.0_f32;
    let until = Instant::now() + time;
    while Instant::now() < until {
        tone.fill()?;
        capture.drain(|packet| {
            if let Packet::Samples(samples) = packet {
                peak = samples.iter().fold(peak, |peak, s| peak.max(s.abs()));
            }
        })?;
        thread::sleep(Duration::from_millis(20));
    }
    Ok(peak)
}

#[test]
#[ignore = "needs an audio output, which build servers do not have"]
fn the_capture_hears_a_program_after_its_volume_in_the_mixer() -> Result<(), Box<dyn Error>> {
    let _com = Com::init_mta()?;
    let first = 0.01;
    let mut tone = Tone::start(first)?;
    let capture = ProcessCapture::start(std::process::id())?;

    for volume in [first, 0.0025] {
        tone.set_volume(volume)?;
        peak_heard(&mut tone, &capture, SETTLE_FOR)?;
        let heard = peak_heard(&mut tone, &capture, LISTEN_FOR)?;
        let expected = TONE_PEAK * volume;
        assert!(
            (heard / expected - 1.0).abs() < 0.1,
            "at volume {volume}, heard {heard:e} instead of {expected:e}"
        );
    }
    Ok(())
}
