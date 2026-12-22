//! Descant constants.

use crate::config::HARMONY_VOICES;

/// Registry id.
pub const DESCANT_ID: &str = "openstudio.descant";
/// Menu name.
pub(super) const NAME: &str = "Descant";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const SOURCE: u32 = 0;
pub(super) const KEY: u32 = 1;
pub(super) const SCALE: u32 = 2;
pub(super) const REFERENCE: u32 = 3;
pub(super) const CORRECTION: u32 = 4;
pub(super) const GLIDE: u32 = 5;
pub(super) const LEAD_LEVEL: u32 = 6;
pub(super) const HARMONY_LEVEL: u32 = 7;
/// Voice `n` (from 0) has the ids from `VOICE_BASE + n * VOICE_STRIDE`.
pub(super) const VOICE_BASE: u32 = 16;
pub(super) const VOICE_STRIDE: u32 = 16;
/// Offsets of one voice's parameters.
pub(super) const ON: u32 = 0;
pub(super) const MODE: u32 = 1;
pub(super) const DEGREE: u32 = 2;
pub(super) const SEMITONES: u32 = 3;
pub(super) const LEVEL: u32 = 4;
pub(super) const PAN: u32 = 5;
pub(super) const KEEP_FORMANTS: u32 = 6;
pub(super) const FORMANT: u32 = 7;
pub(super) const DETUNE: u32 = 8;
pub(super) const DELAY: u32 = 9;

/// Parameter names.
pub(super) const SOURCE_NAME: &str = "Source";
pub(super) const KEY_NAME: &str = "Key";
pub(super) const SCALE_NAME: &str = "Scale";
pub(super) const REFERENCE_NAME: &str = "Reference";
pub(super) const CORRECTION_NAME: &str = "Correction";
pub(super) const GLIDE_NAME: &str = "Glide";
pub(super) const LEAD_LEVEL_NAME: &str = "Lead Level";
pub(super) const HARMONY_LEVEL_NAME: &str = "Harmony Level";
/// Voice parameter names, after the prefix "Voice 1 ".
pub(super) const ON_NAME: &str = "On";
pub(super) const MODE_NAME: &str = "Mode";
pub(super) const DEGREE_NAME: &str = "Degree";
pub(super) const SEMITONES_NAME: &str = "Semitones";
pub(super) const LEVEL_NAME: &str = "Level";
pub(super) const PAN_NAME: &str = "Pan";
pub(super) const KEEP_FORMANTS_NAME: &str = "Keep Formants";
pub(super) const FORMANT_NAME: &str = "Formant";
pub(super) const DETUNE_NAME: &str = "Detune";
pub(super) const DELAY_NAME: &str = "Delay";

/// Prefix of the parameter names of voice `index` (from 0).
pub(super) fn voice_prefix(index: usize) -> String {
    format!("Voice {} ", index + 1)
}

/// Where the voices get their pitches, saved by index: only append.
pub(super) const SOURCES: [&str; 2] = ["Intervals", "MIDI notes"];
pub(super) const SOURCE_MIDI: usize = 1;
/// How a voice measures its interval, saved by index: only append.
pub(super) const MODES: [&str; 2] = ["Scale", "Semitones"];
pub(super) const MODE_SEMITONES: usize = 1;
/// Scale degrees from an octave below to an octave above the lead, saved by
/// index. The names fit seven-note scales; others count the same steps.
pub(super) const DEGREES: [&str; 15] = [
    "Octave down",
    "7th down",
    "6th down",
    "5th down",
    "4th down",
    "3rd down",
    "2nd down",
    "Unison",
    "2nd up",
    "3rd up",
    "4th up",
    "5th up",
    "6th up",
    "7th up",
    "Octave up",
];
/// Index of "Unison" in `DEGREES`.
pub(super) const UNISON: i32 = 7;

/// Ranges and defaults.
pub(super) const SOURCE_DEFAULT: usize = 0;
pub(super) const KEY_DEFAULT: usize = 0;
/// Major.
pub(super) const SCALE_DEFAULT: usize = 1;
pub(super) const MODE_DEFAULT: usize = 0;
/// Frequency of A4 in Hz.
pub(super) const REFERENCE_RANGE: (f64, f64) = (415.0, 466.0);
pub(super) const REFERENCE_DEFAULT: f64 = 440.0;
/// How far the lead and everything stacked on it move to the nearest note.
pub(super) const CORRECTION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const CORRECTION_DEFAULT: f64 = 0.0;
/// Time constant of pitch moves, in ms.
pub(super) const GLIDE_RANGE: (f64, f64) = (0.0, 500.0);
pub(super) const GLIDE_DEFAULT: f64 = 15.0;
/// Levels in dB. The bottom of the range is silence.
pub(super) const LEVEL_RANGE: (f64, f64) = (-60.0, 12.0);
pub(super) const LEAD_LEVEL_DEFAULT: f64 = 0.0;
pub(super) const HARMONY_LEVEL_DEFAULT: f64 = 0.0;
pub(super) const VOICE_LEVEL_DEFAULT: f64 = -6.0;
pub(super) const SEMITONES_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const PAN_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const KEEP_FORMANTS_DEFAULT: bool = true;
pub(super) const FORMANT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const FORMANT_DEFAULT: f64 = 0.0;
/// Detune in cents.
pub(super) const DETUNE_RANGE: (f64, f64) = (-50.0, 50.0);
pub(super) const DETUNE_DEFAULT: f64 = 0.0;
pub(super) const DELAY_RANGE: (f64, f64) = (0.0, 100.0);
pub(super) const DELAY_DEFAULT: f64 = 0.0;

/// What a fresh voice does.
pub(super) struct VoiceDefaults {
    pub(super) on: bool,
    /// Index into `DEGREES`.
    pub(super) degree: usize,
    pub(super) semitones: f64,
    pub(super) pan: f64,
}

/// A third above sounds at first; the other voices wait on useful intervals.
pub(super) const VOICE_DEFAULTS: [VoiceDefaults; HARMONY_VOICES] = [
    VoiceDefaults {
        on: true,
        degree: 9,
        semitones: 4.0,
        pan: -0.3,
    },
    VoiceDefaults {
        on: false,
        degree: 11,
        semitones: 7.0,
        pan: 0.3,
    },
    VoiceDefaults {
        on: false,
        degree: 4,
        semitones: -5.0,
        pan: -0.6,
    },
    VoiceDefaults {
        on: false,
        degree: 0,
        semitones: -12.0,
        pan: 0.6,
    },
];

/// Frames between pitch analyses.
pub(super) const DETECT_HOP: usize = 256;
/// Width of the shifter's crossfade window in ms. Its half is latency.
pub(super) const SHIFT_WINDOW_MS: f64 = 40.0;
/// Time constant in ms of the slow lead pitch that MIDI mode measures
/// vibrato against.
pub(super) const SLOW_PITCH_MS: f64 = 150.0;
/// Semitones the lead may move and still count as vibrato; a larger move is
/// a new note.
pub(super) const VIBRATO_SPAN: f64 = 0.8;
/// Time constant in ms of a voice's delay when its knob moves.
pub(super) const DELAY_SMOOTHING_MS: f64 = 60.0;
/// Analyses without a pitch before the editor's reading clears.
pub(super) const HOLD_ANALYSES: u32 = 12;
/// Lead note assumed before the first pitch: C4.
pub(super) const FIRST_NOTE: i32 = 60;
/// Held notes remembered; the oldest is dropped past this.
pub(super) const MAX_HELD_NOTES: usize = 16;
