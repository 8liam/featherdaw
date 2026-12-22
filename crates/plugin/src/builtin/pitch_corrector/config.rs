//! Pitch corrector constants.

/// Registry id.
pub const PITCH_CORRECTOR_ID: &str = "openstudio.pitch_corrector";
/// Menu name.
pub(super) const NAME: &str = "Pitch Corrector";

/// Parameter ids. Saved in projects: never renumber.
pub const KEY: u32 = 0;
pub const SCALE: u32 = 1;
pub(super) const SPEED: u32 = 2;
pub(super) const HUMANIZE: u32 = 3;
pub(super) const KEEP_FORMANTS: u32 = 4;
pub(super) const MIX: u32 = 5;
pub(super) const REFERENCE: u32 = 6;
pub(super) const LOW_LATENCY: u32 = 7;
pub(super) const RANGE: u32 = 8;
/// The first of twelve note switches, C to B, that the custom scale uses.
pub const NOTE_FIRST: u32 = 9;
/// Where the target note comes from: the scale or held MIDI notes.
pub const TARGET: u32 = 21;
/// What MIDI target mode does while no note is held.
pub const FALLBACK: u32 = 22;

/// Parameter names.
pub(super) const KEY_NAME: &str = "Key";
pub(super) const SCALE_NAME: &str = "Scale";
pub(super) const SPEED_NAME: &str = "Speed";
pub(super) const HUMANIZE_NAME: &str = "Humanize";
pub(super) const KEEP_FORMANTS_NAME: &str = "Keep formants";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const REFERENCE_NAME: &str = "Reference";
pub(super) const LOW_LATENCY_NAME: &str = "Low latency";
pub(super) const RANGE_NAME: &str = "Range";
pub(super) const TARGET_NAME: &str = "Target";
pub(super) const FALLBACK_NAME: &str = "No note";
/// Names of the note switches, C to B.
pub(super) const NOTE_PARAM_NAMES: [&str; 12] = [
    "Note C", "Note C#", "Note D", "Note D#", "Note E", "Note F", "Note F#", "Note G", "Note G#",
    "Note A", "Note A#", "Note B",
];

/// One scale: its menu label and the semitones above the key it allows.
pub(super) struct Scale {
    pub(super) label: &'static str,
    pub(super) steps: &'static [u8],
}

/// Scale choices, in menu order. Saved by index: only append.
pub(super) const SCALES: [Scale; 13] = [
    Scale {
        label: "Chromatic",
        steps: &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    },
    Scale {
        label: "Major",
        steps: &[0, 2, 4, 5, 7, 9, 11],
    },
    Scale {
        label: "Minor",
        steps: &[0, 2, 3, 5, 7, 8, 10],
    },
    Scale {
        label: "Harmonic minor",
        steps: &[0, 2, 3, 5, 7, 8, 11],
    },
    Scale {
        label: "Major pentatonic",
        steps: &[0, 2, 4, 7, 9],
    },
    Scale {
        label: "Minor pentatonic",
        steps: &[0, 3, 5, 7, 10],
    },
    Scale {
        label: "Blues",
        steps: &[0, 3, 5, 6, 7, 10],
    },
    Scale {
        label: "Dorian",
        steps: &[0, 2, 3, 5, 7, 9, 10],
    },
    Scale {
        label: "Phrygian",
        steps: &[0, 1, 3, 5, 7, 8, 10],
    },
    Scale {
        label: "Lydian",
        steps: &[0, 2, 4, 6, 7, 9, 11],
    },
    Scale {
        label: "Mixolydian",
        steps: &[0, 2, 4, 5, 7, 9, 10],
    },
    Scale {
        label: "Locrian",
        steps: &[0, 1, 3, 5, 6, 8, 10],
    },
    // The notes come from the note switches, not from the key.
    Scale {
        label: "Custom",
        steps: &[],
    },
];
/// Index of the custom scale in `SCALES`.
pub const CUSTOM_SCALE: usize = 12;

/// A detection range: the lowest and highest pitch looked for, in Hz.
pub(super) struct VoiceRange {
    pub(super) label: &'static str,
    pub(super) low: f64,
    pub(super) high: f64,
}

/// Range choices, in menu order. Saved by index: only append.
pub(super) const RANGES: [VoiceRange; 5] = [
    VoiceRange {
        label: "Wide",
        low: 55.0,
        high: 2_000.0,
    },
    VoiceRange {
        label: "Bass",
        low: 70.0,
        high: 400.0,
    },
    VoiceRange {
        label: "Tenor",
        low: 100.0,
        high: 600.0,
    },
    VoiceRange {
        label: "Alto",
        low: 150.0,
        high: 900.0,
    },
    VoiceRange {
        label: "Soprano",
        low: 220.0,
        high: 1_300.0,
    },
];

/// Target choices, in menu order. Saved by index: only append.
pub(super) const TARGETS: [&str; 2] = ["Scale", "MIDI"];
/// Index of the MIDI target in `TARGETS`.
pub const MIDI_TARGET: usize = 1;
/// Fallback choices, in menu order. Saved by index: only append.
pub(super) const FALLBACKS: [&str; 2] = ["Scale", "Pass through"];
/// Index of the pass-through fallback in `FALLBACKS`.
pub const PASS_THROUGH: usize = 1;
/// Most MIDI notes held at once; the newest one is the target.
pub(super) const MAX_HELD: usize = 16;

/// Defaults and ranges. Speed is the time a correction takes to settle
/// (0 snaps at once); humanize is the share of vibrato and drift kept.
pub const KEY_DEFAULT: usize = 0;
pub const SCALE_DEFAULT: usize = 0;
pub(super) const SPEED_RANGE: (f64, f64) = (0.0, 500.0);
pub(super) const SPEED_DEFAULT: f64 = 20.0;
pub(super) const HUMANIZE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const HUMANIZE_DEFAULT: f64 = 0.0;
pub(super) const KEEP_FORMANTS_DEFAULT: bool = true;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
/// Frequency of A4 in Hz.
pub(super) const REFERENCE_RANGE: (f64, f64) = (415.0, 466.0);
pub(super) const REFERENCE_DEFAULT: f64 = 440.0;
pub(super) const LOW_LATENCY_DEFAULT: bool = false;
pub(super) const RANGE_DEFAULT: usize = 0;
pub const NOTE_DEFAULT: bool = true;
pub const TARGET_DEFAULT: usize = 0;
pub const FALLBACK_DEFAULT: usize = 0;

/// Frames between pitch analyses.
pub(super) const DETECT_HOP: usize = 256;
/// Frames between pitch analyses in low latency mode.
pub(super) const LOW_LATENCY_HOP: usize = 128;
/// Width of the shifter's crossfade window in ms. Its half is the latency.
pub(super) const SHIFT_WINDOW_MS: f64 = 40.0;
/// The shifter window in low latency mode. Short windows warble on low
/// voices, so this is a choice for monitoring.
pub(super) const LOW_LATENCY_WINDOW_MS: f64 = 8.0;
/// Formant transform frame in low latency mode, in seconds. It rounds up
/// to 256 frames at 48 kHz.
pub(super) const LOW_LATENCY_FORMANT_SECONDS: f64 = 0.005;
/// Bit offset of the high half of a packed readout word.
pub(super) const HIGH_SHIFT: u32 = 32;
/// A packed readout word that holds nothing.
pub(super) const NO_READING: u64 = 0;
/// Semitones the input must move past the midpoint before the target note
/// changes, so a note held between two others does not flutter.
pub(super) const NOTE_HYSTERESIS: f64 = 0.15;
/// Time constant in ms of the slow pitch that humanize measures vibrato
/// and drift against.
pub(super) const HUMANIZE_SMOOTHING_MS: f64 = 150.0;
/// Notes looked at on each side of the input when searching the scale.
pub(super) const NOTE_SEARCH: i32 = 7;
