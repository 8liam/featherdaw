//! Hex FM constants.

pub const HEXFM_ID: &str = "openstudio.hexfm";
pub(super) const NAME: &str = "Hex FM";

/// Operators per voice.
pub(super) const OPERATORS: usize = 6;
/// Filter modes, in the order the shared state-variable filter uses (low
/// pass 0, high pass 1, band pass 2) after "Off".
pub(super) const FILTER_LABELS: [&str; 4] = ["Off", "Low Pass", "High Pass", "Band Pass"];
/// Phase modulation index in radians at a matrix amount of 1.
pub(super) const MAX_INDEX: f64 = 8.0;
/// Highest operator step, in cycles per sample. Faster operators are muted
/// instead of aliasing.
pub(super) const MAX_STEP: f64 = 0.45;
/// The filter's coefficients are refreshed every this many frames.
pub(super) const FILTER_INTERVAL: usize = 8;
/// Filter resonance 0 to 1 maps to state-variable damping 2 to this.
pub(super) const MIN_DAMPING: f64 = 0.06;
/// Key tracking pivots on this MIDI key.
pub(super) const KEY_PIVOT: f64 = 60.0;
/// Filter state below this is flushed to zero to avoid denormals.
pub(super) const FLUSH: f64 = 1e-20;
/// Release of the voice gate envelope beyond the longest operator release.
pub(super) const GATE_ATTACK_MS: f64 = 0.5;
