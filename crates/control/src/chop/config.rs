//! Chop constants.

use std::ops::RangeInclusive;

/// Undo label of a chop.
pub const CHOP_LABEL: &str = "Chop audio";
/// Ends the name of a slicer channel made by a chop.
pub const CHOP_NAME_SUFFIX: &str = "chops";
/// Decimals kept in seconds: a tenth of a millisecond.
pub const SECS_SCALE: f64 = 10_000.0;
/// Decimals kept in levels, tempo and confidence.
pub const LEVEL_SCALE: f64 = 100.0;
/// Most onsets an analysis lists.
pub const MAX_ONSETS: usize = 256;
/// Cents in a semitone.
pub const CENTS: i32 = 100;
/// Highest MIDI key.
pub const MAX_KEY: i32 = 127;

/// Ranges of the slice settings, as the Loop Slicer's parameters allow.
pub const SEMITONES: (&str, RangeInclusive<f64>) = ("semitones", -24.0..=24.0);
pub const FINE_CENTS: (&str, RangeInclusive<f64>) = ("cents", -100.0..=100.0);
pub const FORMANT: (&str, RangeInclusive<f64>) = ("formant", -12.0..=12.0);
pub const STRETCH: (&str, RangeInclusive<f64>) = ("stretch", 0.25..=4.0);
pub const GAIN: (&str, RangeInclusive<f64>) = ("gain", 0.0..=1.0);
pub const FADE_IN: (&str, RangeInclusive<f64>) = ("fade_in_ms", 0.0..=1_000.0);
pub const FADE_OUT: (&str, RangeInclusive<f64>) = ("fade_out_ms", 0.0..=1_000.0);
/// List argument named in errors about one slice edit.
pub const SLICES_FIELD: &str = "slices";
