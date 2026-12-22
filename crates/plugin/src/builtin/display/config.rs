//! Constants of the effect editor pictures.

/// Points of a time picture.
pub(in crate::builtin) const TIME_POINTS: usize = 120;
/// Where a burst picture's tone starts and stops, as shares of its width.
pub(in crate::builtin) const BURST_START: f64 = 0.08;
pub(in crate::builtin) const BURST_STOP: f64 = 0.45;
/// The burst picture spans this many times its longest attack plus release.
pub(in crate::builtin) const BURST_SPAN: f64 = 2.2;
/// Shortest span of a burst picture, in milliseconds.
pub(in crate::builtin) const BURST_MIN_MS: f64 = 20.0;
/// Decibels between the top and the bottom of a response picture.
pub(in crate::builtin) const RESPONSE_RANGE_DB: f64 = 24.0;
/// Rate the editor's digital filter responses are computed at.
pub(in crate::builtin) const PREVIEW_RATE: f64 = 48_000.0;
/// Highest frequency, as a share of the preview rate, a response reads.
pub(in crate::builtin) const PREVIEW_TOP: f64 = 0.499;
/// Floor of a level in decibels, so silence stays finite.
pub(in crate::builtin) const FLOOR_GAIN: f64 = 1e-9;
/// Decibels per factor of ten in amplitude.
pub(in crate::builtin) const DB_PER_DECADE: f64 = 20.0;
/// Natural log of 1000: an exponential decay falls 60 dB over `ln 1000`
/// time constants.
pub(in crate::builtin) const LN_1000: f64 = 6.907_755_278_982_137;
/// Depth of the divider mark a crossover picture draws at each split, as a
/// share of the picture's height.
pub(in crate::builtin) const SPLIT_MARK: f32 = 0.14;
/// Decay pictures: seconds across (on a square root axis, so short spaces
/// stay visible) and decibels from top to bottom.
pub(in crate::builtin) const DECAY_SECONDS: f64 = 12.0;
pub(in crate::builtin) const DECAY_FLOOR_DB: f64 = -60.0;
/// Milliseconds an echo picture spans, and the most echoes it draws.
pub(in crate::builtin) const ECHO_SPAN_MS: f64 = 2_000.0;
pub(in crate::builtin) const ECHOES_MAX: usize = 64;
/// LFO cycles a sweep picture shows.
pub(in crate::builtin) const SWEEP_CYCLES: f64 = 2.0;
