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

/// Odd-indexed taps of each halfband filter. Must be even, so the round
/// trip through one stage is a whole number of frames.
pub(super) const HALFBAND_ODD_TAPS: usize = 24;
/// Frames of delay one 2x up-and-down round trip adds at its input rate.
pub(in crate::builtin) const HALFBAND_ROUND_TRIP: usize = HALFBAND_ODD_TAPS;
/// Blackman window weights.
pub(super) const BLACKMAN_A0: f64 = 0.42;
pub(super) const BLACKMAN_A1: f64 = 0.5;
pub(super) const BLACKMAN_A2: f64 = 0.08;

/// Width of the soft knee of every band compressor, in dB.
pub(in crate::builtin) const BAND_KNEE_DB: f32 = 6.0;

/// Most an upward stage lifts a band, in dB.
pub(super) const MAX_LIFT_DB: f32 = 36.0;
/// Below this detector level the upward lift starts fading out, in dBFS,
/// so silence and noise floors are not pulled up.
pub(super) const LIFT_FLOOR_DB: f32 = -70.0;
/// Width of that fade, in dB. Below `LIFT_FLOOR_DB - LIFT_FADE_DB` there is
/// no lift.
pub(super) const LIFT_FADE_DB: f32 = 10.0;
