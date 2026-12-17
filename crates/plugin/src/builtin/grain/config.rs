//! Grain Cloud constants.

pub const GRAIN_ID: &str = "openstudio.grain";
pub(super) const NAME: &str = "Grain Cloud";

pub(in crate::builtin) const WINDOW_LABELS: [&str; 4] =
    ["Hann", "Triangle", "Trapezoid", "Gaussian"];

/// Voices, each a cloud of grains.
pub(super) const VOICES: usize = 8;
/// Grains shared by every voice. A grain that finds no free slot is skipped.
pub(super) const GRAINS: usize = 192;
/// The trapezoid window's rise, as a fraction of the grain.
pub(super) const TRAPEZOID_EDGE: f64 = 0.2;
/// The Gaussian window's width, in grain lengths.
pub(super) const GAUSS_WIDTH: f64 = 0.18;
/// Pan law: the spread of each grain is scaled by this.
pub(super) const PAN_RANGE: f64 = 1.0;
