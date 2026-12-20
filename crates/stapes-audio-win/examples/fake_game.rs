//! A game, as far as Windows and Stapes can tell: a program that plays silence, or a tone.
//!
//! The tests in `crates/stapes-engine/tests/sound` open it.
//!
//! - `fake_game` plays silence. `fake_game <volume>` moves its own slider in the mixer there
//!   once Stapes has given it its first gain, and then plays a tone.
//! - It says on standard output where its slider was when it started to play.
//! - Each line on standard input is a new volume it gives itself. It closes when there are no
//!   more.
//!
//! Like most games, it does not sign what it changes in the mixer.

use std::error::Error;
use std::io::{self, Write};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::{env, ptr, thread};

use stapes_audio_win::{CAPTURE_CHANNELS, CAPTURE_SAMPLE_RATE, Com};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

/// No program measured so far took less from opening its audio to its first sound
/// (`docs/pesquisa/primeiro-som.md`).
const FIRST_SOUND_AFTER: Duration = Duration::from_millis(8);
/// When it gives itself a volume, counted from the same moment. Stapes gives a game its first
/// gain in under a millisecond, so this one undoes it.
const OWN_VOLUME_AFTER: Duration = Duration::from_millis(2);
/// How often the buffer gets what is missing. It holds 200 ms.
const FILL_EVERY: Duration = Duration::from_millis(20);
const BUFFER_DURATION: i64 = 2_000_000;

/// The frames in one cycle of the tone, which makes it 60 Hz: hardly audible, and loud enough
/// to measure.
const CYCLE: u16 = 800;
/// About −30 LUFS.
const TONE_PEAK: f32 = 0.048;

fn main() -> Result<(), Box<dyn Error>> {
    let volume: Option<f32> = env::args().nth(1).map(|text| text.parse()).transpose()?;
    let _com = Com::init_mta()?;
    let mut player = Player::open(if volume.is_some() { TONE_PEAK } else { 0.0 })?;
    let opened = Instant::now();
    if let Some(volume) = volume {
        thread::sleep(OWN_VOLUME_AFTER);
        player.set_volume(volume)?;
    }
    thread::sleep(FIRST_SOUND_AFTER.saturating_sub(opened.elapsed()));
    let first_volume = player.start()?;
    writeln!(io::stdout(), "{first_volume}")?;

    let volumes = volumes_from_input();
    loop {
        match volumes.recv_timeout(FILL_EVERY) {
            Ok(volume) => player.set_volume(volume)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        player.fill()?;
    }
}

/// The volumes asked for on standard input, until it closes.
fn volumes_from_input() -> Receiver<f32> {
    let (asked, volumes) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lines().map_while(Result::ok) {
            let Ok(volume) = line.trim().parse() else {
                return;
            };
            if asked.send(volume).is_err() {
                return;
            }
        }
    });
    volumes
}

/// A stream on the default output, and its slider in the mixer.
struct Player {
    client: IAudioClient,
    render: IAudioRenderClient,
    slider: ISimpleAudioVolume,
    /// In frames.
    buffer: u32,
    /// One cycle of what it plays, and where in it the next frame is.
    wave: Vec<f32>,
    next: usize,
}

impl Player {
    /// Opens the stream, which is when Windows tells Stapes about it.
    fn open(peak: f32) -> windows_core::Result<Self> {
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
        let turn = |at| std::f32::consts::TAU * f32::from(at) / f32::from(CYCLE);
        // SAFETY: standard WASAPI calls on an MTA thread, in the documented order, on objects
        // that the calls before returned alive. `format` outlives `Initialize`.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let output = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                flags,
                BUFFER_DURATION,
                0,
                &raw const format,
                None,
            )?;
            Ok(Self {
                render: client.GetService()?,
                slider: client.GetService()?,
                buffer: client.GetBufferSize()?,
                client,
                wave: (0..CYCLE).map(|at| peak * turn(at).sin()).collect(),
                next: 0,
            })
        }
    }

    /// Starts to play. Returns where the slider was right before it.
    fn start(&mut self) -> windows_core::Result<f32> {
        self.fill()?;
        // SAFETY: both objects are live, and the stream was not started yet.
        unsafe {
            let volume = self.slider.GetMasterVolume()?;
            self.client.Start()?;
            Ok(volume)
        }
    }

    fn set_volume(&self, volume: f32) -> windows_core::Result<()> {
        // SAFETY: `slider` is live, and a null signature is how a change goes unsigned.
        unsafe { self.slider.SetMasterVolume(volume, ptr::null()) }
    }

    /// Writes what it plays into the free part of the buffer.
    fn fill(&mut self) -> windows_core::Result<()> {
        // SAFETY: the buffer holds `free` frames of two f32 channels, as asked in `open`, and is
        // written only between GetBuffer and ReleaseBuffer.
        unsafe {
            let free = self.buffer - self.client.GetCurrentPadding()?;
            #[allow(clippy::cast_ptr_alignment)]
            let mut frame = self.render.GetBuffer(free)?.cast::<[f32; 2]>();
            for _ in 0..free {
                frame.write([self.wave[self.next]; 2]);
                frame = frame.add(1);
                self.next = (self.next + 1) % self.wave.len();
            }
            self.render.ReleaseBuffer(free, 0)
        }
    }
}
