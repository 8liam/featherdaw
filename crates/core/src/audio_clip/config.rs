//! Limits of the audio clip settings.

/// Highest pitch shift of an audio clip, in cents (one octave up).
pub const CLIP_PITCH_CENTS_MAX: i16 = 1200;
/// Lowest pitch shift of an audio clip, in cents (one octave down).
pub const CLIP_PITCH_CENTS_MIN: i16 = -1200;
/// Cents in one semitone.
pub const CENTS_PER_SEMITONE: i16 = 100;
/// Cents in one octave.
pub const CENTS_PER_OCTAVE: f64 = 1200.0;
/// Parts per million that mean "unchanged" in a stretch ratio.
pub const STRETCH_UNITY_PPM: u32 = 1_000_000;
/// Shortest stretch: a quarter of the original length.
pub const STRETCH_RATIO_MIN: f64 = 0.25;
/// Longest stretch: four times the original length.
pub const STRETCH_RATIO_MAX: f64 = 4.0;
/// Source tempos are stored in thousandths of a beat per minute.
pub const SOURCE_BPM_SCALE: f64 = 1000.0;
/// Ratios closer to 1.0 than this play the original audio.
pub const STRETCH_EPSILON: f64 = 1e-6;
/// Highest clip gain, in millibels (+24 dB).
pub const CLIP_GAIN_MILLIBELS_MAX: i16 = 2400;
/// Lowest clip gain, in millibels (-60 dB).
pub const CLIP_GAIN_MILLIBELS_MIN: i16 = -6000;
/// Millibels in one decibel.
pub const MILLIBELS_PER_DB: f32 = 100.0;
/// Decibels per factor of ten in amplitude.
pub const DB_PER_DECADE: f32 = 20.0;
