//! The standard's meter.

use core::time::Duration;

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
        Self::with_mode(format, Mode::I)
    }

    /// Creates a meter that only follows the last 400 ms, so it never grows, however long it
    /// runs: [`integrated`](Self::integrated) is always `None`.
    ///
    /// # Errors
    ///
    /// Fails for formats with no channels or a zero sample rate.
    pub fn momentary_only(format: Format) -> Result<Self, LoudnessError> {
        Self::with_mode(format, Mode::M)
    }

    fn with_mode(format: Format, mode: Mode) -> Result<Self, LoudnessError> {
        if format.channels == 0 || format.sample_rate == 0 {
            return Err(LoudnessError::UnsupportedFormat {
                channels: format.channels,
                sample_rate: format.sample_rate,
            });
        }
        let meter = EbuR128::new(u32::from(format.channels), format.sample_rate, mode)?;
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

    /// Forgets everything pushed so far.
    pub fn reset(&mut self) {
        self.meter.reset();
        self.frames = 0;
    }

    /// Integrated loudness of everything pushed so far, with silence gated out.
    ///
    /// `None` until at least one 400 ms block above the silence gate was heard.
    #[must_use]
    pub fn integrated(&self) -> Option<Lufs> {
        to_lufs(self.meter.loudness_global())
    }

    /// Loudness of the last 400 ms. `None` while they are silent.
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
    use crate::signal::{STEREO, second_of};

    fn meter_after(seconds: u32, loudness: f32) -> LoudnessMeter {
        let mut meter = LoudnessMeter::new(STEREO).unwrap();
        let second = second_of(loudness);
        for _ in 0..seconds {
            meter.push(&second).unwrap();
        }
        meter
    }

    fn reads(meter: &LoudnessMeter, expected: f32) -> bool {
        let reading = meter.integrated().unwrap().get();
        (reading - expected).abs() <= 0.1
    }

    /// EBU Tech 3341, test case 1: stereo 1 kHz sine at −23 dBFS reads −23.0 ±0.1 LUFS.
    #[test]
    fn matches_ebu_tech_3341_case_1() {
        assert!(reads(&meter_after(20, -23.0), -23.0));
    }

    /// EBU Tech 3341, test case 2: stereo 1 kHz sine at −33 dBFS reads −33.0 ±0.1 LUFS.
    #[test]
    fn matches_ebu_tech_3341_case_2() {
        assert!(reads(&meter_after(20, -33.0), -33.0));
    }

    #[test]
    fn silence_has_no_reading_and_does_not_drag_one_down() {
        let mut meter = LoudnessMeter::new(STEREO).unwrap();
        let silence = vec![0.0; 2 * 48_000];
        for _ in 0..10 {
            meter.push(&silence).unwrap();
        }
        assert!(meter.integrated().is_none() && meter.momentary().is_none());
        assert_eq!(meter.heard(), Duration::from_secs(10));

        for _ in 0..10 {
            meter.push(&second_of(-23.0)).unwrap();
        }
        assert!(reads(&meter, -23.0));
    }

    #[test]
    fn a_meter_that_was_reset_heard_nothing() {
        let mut meter = meter_after(2, -10.0);
        meter.reset();
        assert_eq!(meter.heard(), Duration::ZERO);
        assert!(meter.integrated().is_none());
        meter.push(&second_of(-30.0)).unwrap();
        assert!(reads(&meter, -30.0));
    }

    #[test]
    fn a_momentary_meter_follows_the_level_and_nothing_else() {
        let mut meter = LoudnessMeter::momentary_only(STEREO).unwrap();
        meter.push(&second_of(-23.0)).unwrap();
        let now = meter.momentary().unwrap().get();
        assert!((now - -23.0).abs() <= 0.1);
        assert!(meter.integrated().is_none());
    }

    #[test]
    fn rejects_partial_frames_and_empty_formats() {
        let mut meter = LoudnessMeter::new(STEREO).unwrap();
        assert!(matches!(
            meter.push(&[0.0; 3]),
            Err(LoudnessError::PartialFrame { .. })
        ));
        let no_channels = Format {
            channels: 0,
            ..STEREO
        };
        assert!(LoudnessMeter::new(no_channels).is_err());
    }
}
