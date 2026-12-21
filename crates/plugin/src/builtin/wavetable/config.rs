//! Wavetable constants: labels, sizes and tuning numbers.

pub const WAVETABLE_ID: &str = "openstudio.wavetable";
pub(super) const NAME: &str = "Wavetable";

/// Wavetable oscillators per voice.
pub(super) const OSCILLATORS: usize = 2;
/// Most unison copies of one oscillator.
pub(super) const MAX_UNISON: usize = 8;
/// Voices sounding at once.
pub(super) const VOICES: usize = 16;
/// Keys remembered for last-note priority in the mono modes.
pub(super) const HELD_NOTES: usize = 16;
/// Envelopes: 1 is the amplitude, 2 is free.
pub(super) const ENVELOPES: usize = 2;
/// LFOs per voice.
pub(super) const LFOS: usize = 2;
/// Rows of the modulation matrix.
pub(super) const MOD_SLOTS: usize = 8;
/// Frames between updates of modulation, pitch and filter coefficients.
pub(super) const CONTROL_FRAMES: usize = 16;

/// Samples in one cycle of the widest band-limited copy.
pub(super) const FRAME_SIZE: usize = 2048;
/// Frames each table morphs through.
pub(super) const TABLE_FRAMES: usize = 16;
/// Band-limited copies per frame, one per octave: copy `n` keeps harmonics
/// up to `FRAME_SIZE / 2 >> n`.
pub(super) const MIP_LEVELS: usize = 11;
/// Samples per period of the top harmonic kept in each copy, so linear
/// interpolation stays clean.
pub(super) const MIP_OVERSAMPLE: usize = 8;
/// Shortest copy.
pub(super) const MIN_MIP_LEN: usize = 64;
/// Highest harmonic of the top harmonic, in cycles per sample. The chosen
/// copy keeps every harmonic below it.
pub(super) const MAX_HARMONIC_STEP: f64 = 0.5;

/// The built-in tables, in value order. Every one is generated from a formula.
pub(super) const TABLE_LABELS: [&str; 10] = [
    "Basic Shapes",
    "Saw to Square",
    "Pulse Width",
    "Vowels",
    "Harmonic Sweep",
    "Digital Steps",
    "Hard Sync",
    "Wavefold",
    "Drawbars",
    "Comb Sweep",
];
pub(super) const TABLE_COUNT: usize = TABLE_LABELS.len();

pub(super) const SUB_SHAPES: [&str; 3] = ["Sine", "Triangle", "Square"];
pub(super) const SUB_OCTAVES: [&str; 2] = ["-1 Oct", "-2 Oct"];

pub(super) const FILTER_MODES: [&str; 3] = ["Low Pass", "High Pass", "Band Pass"];
pub(super) const FILTER_SLOPES: [&str; 2] = ["12 dB", "24 dB"];
/// State-variable filter modes, in the order the shared filter uses.
pub(super) const MODE_LOW: usize = 0;
pub(super) const MODE_HIGH: usize = 1;
pub(super) const MODE_BAND: usize = 2;
pub(super) const SLOPE_24: usize = 1;
/// Resonance 0 to 1 maps to state-variable damping from 2 to this.
pub(super) const MIN_DAMPING: f64 = 0.05;
/// Damping of the second stage of the 24 dB slope: no extra peak.
pub(super) const SECOND_STAGE_DAMPING: f64 = std::f64::consts::SQRT_2;
/// Drive 0 to 1 multiplies the filter input by 1 to this.
pub(super) const MAX_DRIVE: f64 = 12.0;
/// Key tracking pivots on this MIDI key.
pub(super) const KEY_PIVOT: f64 = 60.0;
/// Cutoff limits after modulation.
pub(super) const CUTOFF_RANGE: (f64, f64) = (16.0, 22_000.0);

pub(super) const LFO_SHAPES: [&str; 5] = ["Sine", "Triangle", "Saw", "Square", "Random"];
pub(super) const LFO_SINE: usize = 0;
pub(super) const LFO_TRIANGLE: usize = 1;
pub(super) const LFO_SAW: usize = 2;
pub(super) const LFO_SQUARE: usize = 3;

pub(super) const VOICE_MODES: [&str; 3] = ["Poly", "Mono", "Legato"];
pub(super) const MODE_POLY: usize = 0;
pub(super) const MODE_LEGATO: usize = 2;

/// Matrix sources, in value order.
pub(super) const MOD_SOURCES: [&str; 8] = [
    "Off", "Env 1", "Env 2", "LFO 1", "LFO 2", "Velocity", "Key", "Random",
];
pub(super) const SOURCE_ENV_1: usize = 1;
pub(super) const SOURCE_ENV_2: usize = 2;
pub(super) const SOURCE_LFO_1: usize = 3;
pub(super) const SOURCE_LFO_2: usize = 4;
pub(super) const SOURCE_VELOCITY: usize = 5;
pub(super) const SOURCE_KEY: usize = 6;
pub(super) const SOURCE_RANDOM: usize = 7;

/// Matrix destinations, in value order.
pub(super) const MOD_DESTINATIONS: [&str; 17] = [
    "Off",
    "Osc 1 Position",
    "Osc 2 Position",
    "Osc 1 Pitch",
    "Osc 2 Pitch",
    "Pitch",
    "Osc 1 Level",
    "Osc 2 Level",
    "Osc 1 Detune",
    "Osc 2 Detune",
    "Sub Level",
    "Noise Level",
    "Cutoff",
    "Resonance",
    "Drive",
    "Amp",
    "Pan",
];
pub(super) const DEST_COUNT: usize = MOD_DESTINATIONS.len();
/// Destination values, by meaning.
pub(super) const DEST_POSITION: [usize; OSCILLATORS] = [1, 2];
pub(super) const DEST_OSC_PITCH: [usize; OSCILLATORS] = [3, 4];
pub(super) const DEST_PITCH: usize = 5;
pub(super) const DEST_OSC_LEVEL: [usize; OSCILLATORS] = [6, 7];
pub(super) const DEST_DETUNE: [usize; OSCILLATORS] = [8, 9];
pub(super) const DEST_SUB: usize = 10;
pub(super) const DEST_NOISE: usize = 11;
pub(super) const DEST_CUTOFF: usize = 12;
pub(super) const DEST_RESONANCE: usize = 13;
pub(super) const DEST_DRIVE: usize = 14;
pub(super) const DEST_AMP: usize = 15;
pub(super) const DEST_PAN: usize = 16;
/// What an amount of 1 means at each pitch-like destination.
pub(super) const MOD_PITCH_SEMITONES: f64 = 24.0;
pub(super) const MOD_CUTOFF_SEMITONES: f64 = 72.0;
pub(super) const MOD_DETUNE_CENTS: f64 = 100.0;

/// Key source: keys this far from the pivot read as -1 and 1.
pub(super) const KEY_SPAN: f64 = 60.0;
/// The unison pan spread at Spread 1 reaches hard left and right.
pub(super) const UNISON_LEVEL_EXPONENT: f64 = 0.5;
/// Noise colour 0 to 1 maps a one-pole low pass from this to 1.
pub(super) const NOISE_DARKEST: f64 = 0.02;
/// Values below this are flushed to zero to avoid denormals.
pub(super) const FLUSH: f64 = 1e-20;
/// Gain of the voice mix before the output saturator.
pub(super) const VOICE_GAIN: f64 = 0.5;
