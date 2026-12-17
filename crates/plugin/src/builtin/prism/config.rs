//! Prism constants: sizes, labels and the scaling of modulation.

/// Registry id.
pub const PRISM_ID: &str = "openstudio.prism";
/// Menu name.
pub(super) const NAME: &str = "Prism";

/// Voices sounding at once.
pub(super) const POLYPHONY: usize = 16;
/// Most unison voices per oscillator.
pub(super) const MAX_UNISON: usize = 16;
/// Wavetable oscillators.
pub(super) const OSCILLATORS: usize = 2;
/// Filters per voice.
pub(super) const FILTERS: usize = 2;
/// Envelopes; the first one shapes the amplitude.
pub(super) const ENVELOPES: usize = 4;
/// Low-frequency oscillators.
pub(super) const LFOS: usize = 4;
/// Rows of the modulation matrix.
pub(super) const MOD_SLOTS: usize = 8;
/// Frames between modulation updates.
pub(super) const CONTROL_FRAMES: usize = 16;
/// Notes the mono modes remember for fallback.
pub(super) const HELD_NOTES: usize = 128;

/// Samples in one wavetable frame, the usual single-cycle convention.
pub(super) const FRAME_SIZE: usize = 2_048;
/// Highest harmonic a frame holds (one below the frame's Nyquist bin).
pub(super) const MAX_HARMONIC: usize = FRAME_SIZE / 2 - 1;
/// Band-limited copies per frame. Level `n` holds harmonics up to `1024 >> n`.
pub(super) const MIP_LEVELS: usize = 11;
/// Shortest stored copy, so linear interpolation stays smooth.
pub(super) const MIN_MIP_LEN: usize = 64;
/// Frames in each generated table.
pub(super) const BUILTIN_FRAMES: usize = 32;
/// Most frames read from an imported file.
pub(super) const MAX_USER_FRAMES: usize = 256;
/// Fundamental assumed when placing vowel formants on harmonics, in hertz.
pub(super) const FORMANT_FUNDAMENTAL: f64 = 110.0;
/// Formant frequencies and bandwidths (hertz) of the vowels a, e, i, o, u.
pub(super) const VOWELS: [[f64; 3]; 5] = [
    [800.0, 1_150.0, 2_900.0],
    [400.0, 1_600.0, 2_700.0],
    [300.0, 2_300.0, 3_000.0],
    [450.0, 800.0, 2_830.0],
    [325.0, 700.0, 2_530.0],
];
pub(super) const FORMANT_GAINS: [f64; 3] = [1.0, 0.5, 0.25];
pub(super) const FORMANT_WIDTH_HZ: f64 = 90.0;

/// Built-in table names, then the imported table, in parameter value order.
pub(super) const TABLE_LABELS: [&str; 11] = [
    "Classic Morph",
    "Harmonic Ladder",
    "Pulse Width",
    "Vowel Sweep",
    "Odd Even",
    "Single Partial",
    "Sync Sweep",
    "Sine Fold",
    "Prime Partials",
    "Digital Steps",
    "Imported",
];
/// Value of the imported table. Without an imported file it plays the first table.
pub(super) const USER_TABLE: usize = TABLE_LABELS.len() - 1;

pub(super) const WARP_LABELS: [&str; 6] = ["Off", "Sync", "Bend", "Pulse", "Mirror", "FM"];
pub(super) const WARP_SYNC: usize = 1;
pub(super) const WARP_BEND: usize = 2;
pub(super) const WARP_PULSE: usize = 3;
pub(super) const WARP_MIRROR: usize = 4;
pub(super) const WARP_FM: usize = 5;
/// Highest sync ratio at full warp.
pub(super) const SYNC_MAX_RATIO: f64 = 8.0;
/// Phase bend at full warp.
pub(super) const BEND_MAX: f64 = 7.0;
/// Narrowest pulse at full warp, as a share of the cycle.
pub(super) const PULSE_MIN_WIDTH: f64 = 0.05;
/// Phase modulation in cycles at full FM warp.
pub(super) const FM_INDEX: f64 = 1.5;

pub(super) const SUB_SHAPE_LABELS: [&str; 4] = ["Sine", "Triangle", "Saw", "Square"];
pub(super) const SUB_OCTAVE_LABELS: [&str; 3] = ["0", "-1", "-2"];

pub(super) const FILTER_TYPE_LABELS: [&str; 5] =
    ["Low Pass", "High Pass", "Band Pass", "Notch", "Comb"];
pub(super) const FILTER_LOW: usize = 0;
pub(super) const FILTER_HIGH: usize = 1;
pub(super) const FILTER_BAND: usize = 2;
pub(super) const FILTER_NOTCH: usize = 3;
pub(super) const ROUTING_LABELS: [&str; 2] = ["Serial", "Parallel"];
/// Damping (1/Q) at zero and full resonance.
pub(super) const DAMPING_OPEN: f64 = 2.0;
pub(super) const DAMPING_RESONANT: f64 = 0.08;
/// Highest cutoff as a share of the sample rate.
pub(super) const MAX_CUTOFF_RATIO: f64 = 0.45;
pub(super) const MIN_CUTOFF_HZ: f64 = 20.0;
/// Comb delay memory per channel, in frames.
pub(super) const COMB_LEN: usize = 4_096;
/// Comb feedback at full resonance.
pub(super) const COMB_MAX_FEEDBACK: f64 = 0.95;
/// Extra gain of the filter drive at full drive.
pub(super) const DRIVE_MAX_GAIN: f64 = 7.0;
/// Key whose cutoff key tracking leaves alone.
pub(super) const TRACKING_KEY: f64 = 60.0;

/// LFO shapes in parameter value order. New shapes are appended, so saved
/// values keep their shape.
pub(super) const LFO_SHAPE_LABELS: [&str; 14] = [
    "Sine",
    "Triangle",
    "Saw Up",
    "Saw Down",
    "Square",
    "Random",
    "Smooth Random",
    "Steps 4",
    "Steps 8",
    "Gate 50%",
    "Gate 25%",
    "Trance 1",
    "Trance 2",
    "Trance 3",
];
pub(super) const LFO_TRIANGLE: usize = 1;
pub(super) const LFO_SAW_UP: usize = 2;
pub(super) const LFO_SAW_DOWN: usize = 3;
pub(super) const LFO_SQUARE: usize = 4;
/// Sample and hold: a new random level each cycle.
pub(super) const LFO_RANDOM: usize = 5;
pub(super) const LFO_SMOOTH_RANDOM: usize = 6;
/// Staircase shapes and their number of levels.
pub(super) const LFO_STEPS: [(usize, f64); 2] = [(7, 4.0), (8, 8.0)];
/// First gate shape. Each gate is a pattern of `GATE_STEPS` steps per cycle
/// that reads 0.0 while open and -1.0 while closed, so a gate routed to Amp
/// at amount 1.0 plays open steps at full level and silences closed ones.
pub(super) const LFO_GATE: usize = 9;
pub(super) const GATE_STEPS: usize = 16;
/// Open steps of each gate shape, first step in the lowest bit.
pub(super) const GATE_PATTERNS: [u16; 5] = [
    0b0000_0000_1111_1111,
    0b0000_0000_0000_1111,
    0b0110_1101_1011_0101,
    0b0101_1011_0110_1101,
    0b0111_0111_0111_0111,
];
/// Share of a gate step spent ramping into the next one, against clicks.
pub(super) const GATE_EDGE: f64 = 0.05;
/// LFO divisions in parameter value order. New divisions are appended, so
/// saved values keep their division.
pub(super) const DIVISION_LABELS: [&str; 21] = [
    "1/32", "1/16", "1/8T", "1/8", "1/8D", "1/4T", "1/4", "1/4D", "1/2", "1/1", "2/1", "4/1",
    "1/64", "1/32T", "1/32D", "1/16T", "1/16D", "1/2T", "1/2D", "1/1T", "1/1D",
];
/// Quarter notes per LFO cycle for each division.
pub(super) const DIVISION_BEATS: [f64; 21] = [
    0.125,
    0.25,
    1.0 / 3.0,
    0.5,
    0.75,
    2.0 / 3.0,
    1.0,
    1.5,
    2.0,
    4.0,
    8.0,
    16.0,
    0.0625,
    0.125 * 2.0 / 3.0,
    0.1875,
    0.25 * 2.0 / 3.0,
    0.375,
    2.0 * 2.0 / 3.0,
    3.0,
    4.0 * 2.0 / 3.0,
    6.0,
];
/// Tempo synced LFOs assume while the host reports none.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;

pub(super) const SOURCE_LABELS: [&str; 11] = [
    "Off",
    "Env 2",
    "Env 3",
    "Env 4",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "Velocity",
    "Key",
    "Note Random",
];
pub(super) const SOURCE_ENV: usize = 1;
pub(super) const SOURCE_LFO: usize = 4;
pub(super) const SOURCE_VELOCITY: usize = 8;
pub(super) const SOURCE_KEY: usize = 9;
pub(super) const SOURCE_RANDOM: usize = 10;
pub(super) const SOURCES: usize = SOURCE_LABELS.len();

pub(super) const DEST_LABELS: [&str; 17] = [
    "Off",
    "A Position",
    "A Warp",
    "A Pitch",
    "A Level",
    "B Position",
    "B Warp",
    "B Pitch",
    "B Level",
    "Sub Level",
    "Noise Level",
    "F1 Cutoff",
    "F1 Resonance",
    "F2 Cutoff",
    "F2 Resonance",
    "Amp",
    "Pan",
];
/// First destination of each oscillator, then its offsets.
pub(super) const DEST_OSC: [usize; OSCILLATORS] = [1, 5];
pub(super) const DEST_POSITION: usize = 0;
pub(super) const DEST_WARP: usize = 1;
pub(super) const DEST_PITCH: usize = 2;
pub(super) const DEST_LEVEL: usize = 3;
pub(super) const DEST_SUB: usize = 9;
pub(super) const DEST_NOISE: usize = 10;
/// First destination of each filter, then its offsets.
pub(super) const DEST_FILTER: [usize; FILTERS] = [11, 13];
pub(super) const DEST_CUTOFF: usize = 0;
pub(super) const DEST_RESONANCE: usize = 1;
pub(super) const DEST_AMP: usize = 15;
pub(super) const DEST_PAN: usize = 16;
pub(super) const DESTS: usize = DEST_LABELS.len();
/// Semitones of pitch at full modulation.
pub(super) const MOD_PITCH_SEMITONES: f64 = 12.0;
/// Semitones of cutoff at full modulation.
pub(super) const MOD_CUTOFF_SEMITONES: f64 = 72.0;
/// Spread of the key source: this many semitones from the tracking key reads 1.0.
pub(super) const KEY_SOURCE_SPAN: f64 = 60.0;

pub(super) const VOICE_MODE_LABELS: [&str; 3] = ["Poly", "Mono", "Legato"];
pub(super) const VOICE_POLY: usize = 0;
pub(super) const VOICE_MONO: usize = 1;

/// Default detune range: linear unison detune at full amount, in cents
/// either side.
pub(super) const UNISON_MAX_CENTS: f64 = 100.0;
/// Widest detune range, in cents either side.
pub(super) const MAX_DETUNE_RANGE: f64 = 200.0;
/// Shapes of the unison detune spread. Linear spaces the voices evenly up to
/// the detune range; the other two reach `UNISON_WIDE_CENTS` times the range
/// over `UNISON_MAX_CENTS` with the inner voices packed near the centre.
pub(super) const DETUNE_CURVE_LABELS: [&str; 3] = ["Linear", "Exponential", "Supersaw"];
pub(super) const DETUNE_EXPONENTIAL: usize = 1;
pub(super) const DETUNE_SUPERSAW: usize = 2;
/// Unison detune at full amount on the wide curves, in cents either side.
pub(super) const UNISON_WIDE_CENTS: f64 = 200.0;
/// The supersaw curve: detune share at evenly spaced places from the centre
/// out, after the uneven spacing of the classic hardware supersaw.
pub(super) const SUPERSAW_SPACING: [f64; 4] = [0.0, 0.18, 0.57, 1.0];
pub(super) const CENTS_PER_SEMITONE: f64 = 100.0;
pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Highest oscillator step, in cycles per frame.
pub(super) const MAX_STEP: f64 = 0.45;
/// Noise low-pass coefficient at the darkest color.
pub(super) const NOISE_DARKEST: f64 = 0.02;

pub(super) const DISTORTION_SHAPE_LABELS: [&str; 3] = ["Soft", "Hard", "Tube"];
/// The inner distortion's shape list starts with Off.
pub(super) const DISTORTION_SHAPE_OFFSET: f64 = 1.0;
pub(super) const DELAY_SYNC_LABELS: [&str; 10] = [
    "Off", "1/16", "1/8T", "1/8", "1/8D", "1/4T", "1/4", "1/4D", "1/2", "1/1",
];
