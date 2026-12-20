//! Test signals.

use core::f32::consts::TAU;

use crate::Format;

/// 48 kHz stereo.
pub(crate) const STEREO: Format = Format {
    channels: 2,
    sample_rate: 48_000,
};

/// One second of a 1 kHz tone, the same in both channels. At this frequency, a stereo tone
/// with a peak of −23 dBFS reads −23 LUFS (EBU Tech 3341), so `loudness` is also its peak.
// The float and integer conversions are exact for these small values.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub(crate) fn second_of(loudness: f32) -> Vec<f32> {
    let amplitude = 10_f32.powf(loudness / 20.0);
    let rate = STEREO.sample_rate as f32;
    (0..STEREO.sample_rate)
        .map(|n| amplitude * (TAU * 1000.0 * n as f32 / rate).sin())
        .flat_map(|sample| [sample; 2])
        .collect()
}
