//! Tuner constants.

/// Registry id.
pub const TUNER_ID: &str = "openstudio.tuner";
/// Menu name.
pub(super) const NAME: &str = "Tuner";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const REFERENCE: u32 = 0;
/// Parameter names.
pub(super) const REFERENCE_NAME: &str = "Reference";
/// Frequency of A4 in Hz.
pub(super) const REFERENCE_RANGE: (f64, f64) = (415.0, 466.0);
pub(super) const REFERENCE_DEFAULT: f64 = 440.0;

/// Frames between pitch analyses.
pub(super) const DETECT_HOP: usize = 512;
/// Analyses without a pitch before the reading clears.
pub(super) const HOLD_ANALYSES: u32 = 8;
/// Share of the previous reading kept at each analysis, while the pitch
/// stays within `SMOOTHING_SPAN` of it.
pub(super) const SMOOTHING: f64 = 0.6;
/// Semitones the pitch may jump and still be smoothed; larger jumps reset.
pub(super) const SMOOTHING_SPAN: f64 = 0.5;
/// MIDI keys below this octave number start at -1 (key 0 is C-1).
pub(super) const OCTAVE_OFFSET: i32 = 1;
/// Bit offset of the frequency in the packed reading.
pub(super) const FREQUENCY_SHIFT: u32 = 32;
/// The packed reading of no pitch.
pub(super) const NO_READING: u64 = 0;
