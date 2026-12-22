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

/// Undo label of an audio to MIDI conversion.
pub const TO_MIDI_LABEL: &str = "Convert to MIDI";
/// Longest audio converted, in seconds.
pub const TO_MIDI_MAX_SECS: f64 = 900.0;
/// Grid drum hits are quantized to when none is given, in ticks: a step.
pub const DRUM_GRID_TICKS: u64 = 24;
/// Largest quantize grid, in ticks: four bars of 4/4.
pub const GRID_MAX_TICKS: u64 = 1_536;
/// Length given to a drum hit before it becomes a step, in seconds.
pub const HIT_SECS: f64 = 0.05;
/// Milliseconds in a second.
pub const MS_PER_SEC: f64 = 1_000.0;
/// Ranges of the conversion settings.
pub const MIN_NOTE_MS: (&str, RangeInclusive<f64>) = ("min_note_ms", 30.0..=2_000.0);
pub const VOICES: (&str, RangeInclusive<f64>) = ("voices", 1.0..=8.0);
pub const SENSITIVITY: (&str, RangeInclusive<f64>) = ("sensitivity", 0.0..=1.0);
pub const GRID: (&str, RangeInclusive<f64>) = ("grid", 0.0..=GRID_MAX_TICKS as f64);
pub const ROOT: (&str, RangeInclusive<f64>) = ("root", 0.0..=11.0);
pub const KEY: (&str, RangeInclusive<f64>) = ("key", 0.0..=MAX_KEY as f64);
