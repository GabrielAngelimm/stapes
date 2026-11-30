//! Loudness measurement (EBU R128 / ITU-R BS.1770).
//!
//! Feed interleaved `f32` samples into a [`LoudnessMeter`] and read the
//! integrated loudness of everything heard so far. Silence is gated out as
//! the standard requires, so a game that pauses on a black loading screen
//! does not drag its reading down.
//!
//! The heavy lifting is done by the `ebur128` crate, a Rust port of the
//! reference `libebur128`. This crate adds the Stapes units and a smaller,
//! harder-to-misuse surface.

use std::time::Duration;

use ebur128::{EbuR128, Mode};
use stapes_core::Lufs;

/// The shape of the audio being measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    /// Interleaved channels per frame.
    pub channels: u16,
    /// Frames per second.
    pub sample_rate: u32,
}

impl Format {
    /// 48 kHz stereo: what Stapes asks Windows to deliver.
    pub const STEREO_48K: Self = Self {
        channels: 2,
        sample_rate: 48_000,
    };
}

/// Why a meter could not be created or fed.
#[derive(Debug, thiserror::Error)]
pub enum LoudnessError {
    /// The format is not one the standard defines (no channels, no samples).
    #[error("unsupported audio format: {channels} channel(s) at {sample_rate} Hz")]
    UnsupportedFormat {
        /// Requested channels.
        channels: u16,
        /// Requested sample rate.
        sample_rate: u32,
    },
    /// A buffer did not contain a whole number of frames.
    #[error("buffer of {samples} samples is not a whole number of {channels}-channel frames")]
    PartialFrame {
        /// Samples in the buffer.
        samples: usize,
        /// Channels per frame.
        channels: u16,
    },
    /// The underlying meter rejected the data.
    #[error("loudness meter failed: {0}")]
    Meter(#[from] ebur128::Error),
}

/// Accumulates audio and reports its loudness.
pub struct LoudnessMeter {
    meter: EbuR128,
    format: Format,
    frames: u64,
}

impl LoudnessMeter {
    /// Creates a meter for audio in the given format.
    ///
    /// # Errors
    ///
    /// Fails for formats with no channels or a zero sample rate.
    pub fn new(format: Format) -> Result<Self, LoudnessError> {
        if format.channels == 0 || format.sample_rate == 0 {
            return Err(LoudnessError::UnsupportedFormat {
                channels: format.channels,
                sample_rate: format.sample_rate,
            });
        }
        let meter = EbuR128::new(
            u32::from(format.channels),
            format.sample_rate,
            Mode::I | Mode::M,
        )?;
        Ok(Self {
            meter,
            format,
            frames: 0,
        })
    }

    /// Adds interleaved samples, one `f32` per channel per frame, full scale at ±1.0.
    ///
    /// # Errors
    ///
    /// Fails if the buffer holds a partial frame.
    pub fn push(&mut self, interleaved: &[f32]) -> Result<(), LoudnessError> {
        let channels = usize::from(self.format.channels);
        if !interleaved.len().is_multiple_of(channels) {
            return Err(LoudnessError::PartialFrame {
                samples: interleaved.len(),
                channels: self.format.channels,
            });
        }
        self.meter.add_frames_f32(interleaved)?;
        self.frames += u64::try_from(interleaved.len() / channels).unwrap_or(u64::MAX);
        Ok(())
    }

    /// Adds `frames` frames of digital silence (Windows reports silent packets without data).
    ///
    /// # Errors
    ///
    /// Fails only if the underlying meter does.
    pub fn push_silence(&mut self, frames: usize) -> Result<(), LoudnessError> {
        let silence = vec![0.0_f32; frames * usize::from(self.format.channels)];
        self.push(&silence)
    }

    /// Integrated loudness of everything pushed so far.
    ///
    /// `None` until at least one 400 ms block above the silence gate was heard.
    #[must_use]
    pub fn integrated(&self) -> Option<Lufs> {
        to_lufs(self.meter.loudness_global())
    }

    /// Loudness of the last 400 ms, for the live meter.
    #[must_use]
    pub fn momentary(&self) -> Option<Lufs> {
        to_lufs(self.meter.loudness_momentary())
    }

    /// How much audio was pushed, in audio time.
    #[must_use]
    pub fn heard(&self) -> Duration {
        // Integer math: exact for any realistic amount of audio.
        let nanos = u128::from(self.frames) * 1_000_000_000 / u128::from(self.format.sample_rate);
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }
}

/// The meter reports silence as negative infinity and errors as `Err`; both mean "no reading".
fn to_lufs(value: Result<f64, ebur128::Error>) -> Option<Lufs> {
    let value = value.ok().filter(|v| v.is_finite())?;
    // Loudness values live between about −70 and +3 LUFS, well inside f32's exact range.
    #[allow(clippy::cast_possible_truncation)]
    Some(Lufs::new(value as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stereo sine, the same signal in both channels, with the given peak level in dBFS.
    // A test signal generator: the float/integer conversions are exact for these small values.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn sine(frequency: f32, peak_dbfs: f32, seconds: f32, format: Format) -> Vec<f32> {
        let amplitude = 10_f32.powf(peak_dbfs / 20.0);
        let frames = (seconds * format.sample_rate as f32) as usize;
        let mut samples = Vec::with_capacity(frames * usize::from(format.channels));
        for n in 0..frames {
            let t = n as f32 / format.sample_rate as f32;
            let value = amplitude * (core::f32::consts::TAU * frequency * t).sin();
            samples.extend(core::iter::repeat_n(value, usize::from(format.channels)));
        }
        samples
    }

    fn integrated_of(samples: &[f32]) -> Option<f32> {
        let mut meter = LoudnessMeter::new(Format::STEREO_48K).unwrap();
        meter.push(samples).unwrap();
        meter.integrated().map(Lufs::get)
    }

    /// EBU Tech 3341, test case 1: stereo 1 kHz sine at −23 dBFS reads −23.0 ±0.1 LUFS.
    #[test]
    fn matches_ebu_tech_3341_case_1() {
        let reading = integrated_of(&sine(1000.0, -23.0, 20.0, Format::STEREO_48K)).unwrap();
        assert!((reading - -23.0).abs() <= 0.1, "read {reading} LUFS");
    }

    /// EBU Tech 3341, test case 2: stereo 1 kHz sine at −33 dBFS reads −33.0 ±0.1 LUFS.
    #[test]
    fn matches_ebu_tech_3341_case_2() {
        let reading = integrated_of(&sine(1000.0, -33.0, 20.0, Format::STEREO_48K)).unwrap();
        assert!((reading - -33.0).abs() <= 0.1, "read {reading} LUFS");
    }

    #[test]
    fn silence_has_no_reading() {
        let mut meter = LoudnessMeter::new(Format::STEREO_48K).unwrap();
        meter.push_silence(48_000 * 5).unwrap();
        assert!(meter.integrated().is_none());
        assert_eq!(meter.heard(), Duration::from_secs(5));
    }

    #[test]
    fn silent_stretches_do_not_drag_the_reading_down() {
        let mut meter = LoudnessMeter::new(Format::STEREO_48K).unwrap();
        meter.push_silence(48_000 * 10).unwrap();
        meter
            .push(&sine(1000.0, -23.0, 10.0, Format::STEREO_48K))
            .unwrap();
        let reading = meter.integrated().map(Lufs::get).unwrap();
        assert!((reading - -23.0).abs() <= 0.1, "read {reading} LUFS");
    }

    #[test]
    fn rejects_partial_frames_and_empty_formats() {
        let mut meter = LoudnessMeter::new(Format::STEREO_48K).unwrap();
        assert!(matches!(
            meter.push(&[0.0; 3]),
            Err(LoudnessError::PartialFrame { .. })
        ));
        let mono_zero = Format {
            channels: 0,
            sample_rate: 48_000,
        };
        assert!(LoudnessMeter::new(mono_zero).is_err());
    }
}
