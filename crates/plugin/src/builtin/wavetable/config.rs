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
/// The first envelopes: 1 is the amplitude, 2 is free. Env 3 was appended.
pub(super) const ENVELOPES: usize = 2;
/// Filters per voice.
pub(super) const FILTERS: usize = 2;
/// MIDI channels, each with its own pitch bend.
pub(super) const MIDI_CHANNELS: usize = 16;
/// The channel whose bend moves every note, as the MPE master channel does.
pub(super) const MASTER_CHANNEL: usize = 0;
/// LFOs per voice.
pub(super) const LFOS: usize = 2;
/// Rows of the modulation matrix.
pub(super) const MOD_SLOTS: usize = 8;
/// Frames between updates of modulation, pitch and filter coefficients.
pub(super) const CONTROL_FRAMES: usize = 16;

/// Samples in one cycle of the widest band-limited copy.
pub(super) const FRAME_SIZE: usize = 2048;
/// Frames each built-in table morphs through.
pub(super) const TABLE_FRAMES: usize = 16;
/// Band-limited copies per frame, one per octave: copy `n` keeps harmonics
/// up to `FRAME_SIZE / 2 >> n`.
pub(super) const MIP_LEVELS: usize = 11;
/// Samples per period of the top harmonic kept in each copy, so linear
/// interpolation stays clean.
pub(super) const MIP_OVERSAMPLE: usize = 8;
/// The same for the copies warps read, from this level up. The copies below
/// it only play low notes, whose top harmonics are faint.
pub(super) const WARP_OVERSAMPLE: usize = 32;
pub(super) const DENSE_LEVEL: usize = 4;
/// Shortest copy, plain and from `DENSE_LEVEL` up for warps.
pub(super) const MIN_MIP_LEN: usize = 64;
pub(super) const MIN_WARP_LEN: usize = 256;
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

/// Phase warps, in value order.
pub(super) const WARP_MODES: [&str; 6] = ["Off", "Bend +", "Bend -", "Sync", "Mirror", "FM"];
pub(super) const WARP_OFF: usize = 0;
pub(super) const WARP_BEND_UP: usize = 1;
pub(super) const WARP_BEND_DOWN: usize = 2;
pub(super) const WARP_SYNC: usize = 3;
pub(super) const WARP_MIRROR: usize = 4;
pub(super) const WARP_FM: usize = 5;
/// Steepest part of a full bend, over the unbent slope. Below 1 the phase
/// never runs backwards.
pub(super) const MAX_BEND: f64 = 0.95;
/// Hard sync ratio at a warp of 1.
pub(super) const MAX_SYNC_RATIO: f64 = 8.0;
/// Fastest step a synced read may take, in cycles per sample of the fast rate.
pub(super) const MAX_SYNC_STEP: f64 = 0.09;
/// How far each side of a sync restart the old run fades into the new, in
/// samples of the fast rate.
pub(super) const SYNC_FADE: f64 = 2.5;
/// Phase speed a modulator and its carrier's harmonics share, in cycles per
/// sample.
pub(super) const FM_BANDWIDTH: f64 = 0.5;
/// How much faster the oscillators run while one is synced or FM
/// warped.
pub(super) const OVERSAMPLE: usize = 2;
/// Taps of the filter that brings them back down.
pub(super) const DECIMATOR_TAPS: usize = 64;
/// Its corner, in cycles per sample of the fast rate: 0.25 folds.
pub(super) const DECIMATOR_CORNER: f64 = 0.215;
/// Its Kaiser window's shape: about 70 dB of stopband.
pub(super) const DECIMATOR_BETA: f64 = 6.8;
/// Corner of the high pass that takes out the DC a warp leaves, in hertz.
pub(super) const WARP_DC_HZ: f64 = 5.0;
/// Phase swing of full FM, in cycles.
pub(super) const MAX_FM_DEPTH: f64 = 1.0;

pub(super) const SUB_SHAPES: [&str; 3] = ["Sine", "Triangle", "Square"];
pub(super) const SUB_OCTAVES: [&str; 2] = ["-1 Oct", "-2 Oct"];

pub(super) const FILTER_MODES: [&str; 3] = ["Low Pass", "High Pass", "Band Pass"];
pub(super) const FILTER_SLOPES: [&str; 2] = ["12 dB", "24 dB"];
pub(super) const FILTER_ROUTINGS: [&str; 2] = ["Serial", "Parallel"];
pub(super) const ROUTING_PARALLEL: usize = 1;
/// Level of each filter in the parallel mix.
pub(super) const PARALLEL_GAIN: f64 = 0.5;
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
pub(super) const MOD_SOURCES: [&str; 9] = [
    "Off", "Env 1", "Env 2", "LFO 1", "LFO 2", "Velocity", "Key", "Random", "Env 3",
];
pub(super) const SOURCE_ENV_1: usize = 1;
pub(super) const SOURCE_ENV_2: usize = 2;
pub(super) const SOURCE_LFO_1: usize = 3;
pub(super) const SOURCE_LFO_2: usize = 4;
pub(super) const SOURCE_VELOCITY: usize = 5;
pub(super) const SOURCE_KEY: usize = 6;
pub(super) const SOURCE_RANDOM: usize = 7;
pub(super) const SOURCE_ENV_3: usize = 8;

/// Matrix destinations, in value order.
pub(super) const MOD_DESTINATIONS: [&str; 21] = [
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
    "Osc 1 Warp",
    "Osc 2 Warp",
    "Cutoff 2",
    "Resonance 2",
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
pub(super) const DEST_CUTOFF: [usize; FILTERS] = [12, 19];
pub(super) const DEST_RESONANCE: [usize; FILTERS] = [13, 20];
pub(super) const DEST_DRIVE: usize = 14;
pub(super) const DEST_AMP: usize = 15;
pub(super) const DEST_PAN: usize = 16;
pub(super) const DEST_WARP: [usize; OSCILLATORS] = [17, 18];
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
