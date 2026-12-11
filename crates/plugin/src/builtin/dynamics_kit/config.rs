//! Constants of the shared mastering building blocks.

/// Most bands a splitter or band engine handles.
pub(in crate::builtin) const MAX_BANDS: usize = 5;
/// Most crossover points, one fewer than the bands.
pub(in crate::builtin) const MAX_CROSSOVERS: usize = MAX_BANDS - 1;
/// Smallest ratio between neighbouring crossover frequencies. Higher
/// crossovers are pushed up to keep this spacing.
pub(super) const CROSSOVER_MIN_SPACING: f64 = 1.25;
/// Highest crossover frequency as a share of the sample rate.
pub(super) const CROSSOVER_MAX_RATIO: f64 = 0.45;

/// Width of the soft knee of every band compressor, in dB.
pub(super) const BAND_KNEE_DB: f32 = 6.0;
