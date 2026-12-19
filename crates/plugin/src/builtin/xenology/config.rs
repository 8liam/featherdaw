//! Xenology constants: labels, ranges and tuning numbers.

pub const XENOLOGY_ID: &str = "openstudio.xenology";
pub(super) const NAME: &str = "Xenology";

/// Partials in one tone.
pub(super) const PARTIALS: usize = 4;
/// Voices sounding at once, unison copies included.
pub(super) const VOICES: usize = 16;
/// Most unison copies of one note.
pub(super) const MAX_UNISON: usize = 4;
/// Keys remembered for last-note priority in the mono modes.
pub(super) const HELD_NOTES: usize = 16;
/// Slots in the modulation matrix.
pub(super) const MOD_SLOTS: usize = 8;
/// Tone-level macros.
pub(super) const MACROS: usize = 4;
/// LFOs per partial.
pub(super) const LFOS: usize = 2;
/// Frames between updates of pitch, filter, LFO and pan.
pub(super) const CONTROL_FRAMES: usize = 16;

/// Partial oscillator types, in value order.
pub(super) const WAVE_LABELS: [&str; 15] = [
    "Saw",
    "Square",
    "Triangle",
    "Sine",
    "Super Saw",
    "Tine",
    "Bell",
    "Organ",
    "Strings",
    "Choir",
    "Brass",
    "Pluck",
    "Sine Body",
    "Bass",
    "Noise",
];
/// Wave values of the virtual-analog shapes.
pub(super) const WAVE_SAW: usize = 0;
pub(super) const WAVE_SQUARE: usize = 1;
pub(super) const WAVE_TRIANGLE: usize = 2;
pub(super) const WAVE_SINE: usize = 3;
pub(super) const WAVE_SUPER_SAW: usize = 4;
/// First of the generated multisample-style waves; they run up to `WAVE_NOISE`.
pub(super) const WAVE_FIRST_TABLE: usize = 5;
pub(super) const WAVE_NOISE: usize = 14;
/// Generated waves.
pub(super) const TABLE_WAVES: usize = WAVE_NOISE - WAVE_FIRST_TABLE;

pub(super) const FILTER_LABELS: [&str; 6] = [
    "Off",
    "Low Pass",
    "High Pass",
    "Band Pass",
    "Peak",
    "Ladder",
];
pub(super) const FILTER_OFF: usize = 0;
pub(super) const FILTER_LOW: usize = 1;
pub(super) const FILTER_HIGH: usize = 2;
pub(super) const FILTER_BAND: usize = 3;
pub(super) const FILTER_PEAK: usize = 4;
pub(super) const FILTER_LADDER: usize = 5;

pub(super) const LFO_SHAPE_LABELS: [&str; 5] =
    ["Sine", "Triangle", "Saw", "Square", "Sample & Hold"];

pub(super) const STRUCTURE_LABELS: [&str; 4] = ["Off", "Ring", "Cross FM", "Sync"];
pub(super) const STRUCTURE_RING: usize = 1;
pub(super) const STRUCTURE_FM: usize = 2;
pub(super) const STRUCTURE_SYNC: usize = 3;

pub(super) const VOICE_MODE_LABELS: [&str; 3] = ["Poly", "Mono", "Legato"];
pub(super) const MODE_POLY: usize = 0;
pub(super) const MODE_LEGATO: usize = 2;

pub(super) const MOD_SOURCE_LABELS: [&str; 7] = [
    "Off", "Macro 1", "Macro 2", "Macro 3", "Macro 4", "Velocity", "Key",
];
pub(super) const SOURCE_FIRST_MACRO: usize = 1;
pub(super) const SOURCE_VELOCITY: usize = 5;
pub(super) const SOURCE_KEY: usize = 6;
pub(super) const MOD_TARGET_LABELS: [&str; 5] =
    ["All", "Partial 1", "Partial 2", "Partial 3", "Partial 4"];
pub(super) const MOD_DEST_LABELS: [&str; 7] = [
    "Level",
    "Pitch",
    "Cutoff",
    "Resonance",
    "Pan",
    "Wave Mod",
    "Filter Env",
];
pub(super) const MOD_DESTS: usize = MOD_DEST_LABELS.len();
pub(super) const DEST_LEVEL: usize = 0;
pub(super) const DEST_PITCH: usize = 1;
pub(super) const DEST_CUTOFF: usize = 2;
pub(super) const DEST_RESONANCE: usize = 3;
pub(super) const DEST_PAN: usize = 4;
pub(super) const DEST_WAVE_MOD: usize = 5;
pub(super) const DEST_FILTER_ENV: usize = 6;
/// Full-scale reach of a matrix row on pitch (semitones) and cutoff (octaves).
pub(super) const MOD_PITCH_RANGE: f64 = 24.0;
pub(super) const MOD_CUTOFF_OCTAVES: f64 = 6.0;

pub(super) const FX_LABELS: [&str; 10] = [
    "Off",
    "Chorus",
    "Phaser",
    "Flanger",
    "Rotary",
    "Overdrive",
    "Bitcrush",
    "Tape Echo",
    "Stereo Delay",
    "Lo-Fi",
];
pub(super) const FX_ROTARY: usize = 4;

/// Semitones of pitch envelope either way.
pub(super) const PITCH_ENV_RANGE: f64 = 48.0;
/// Octaves of the filter envelope and of an LFO's filter depth at full scale.
pub(super) const FILTER_ENV_OCTAVES: f64 = 7.0;
pub(super) const LFO_FILTER_OCTAVES: f64 = 4.0;
/// Semitones of an LFO's pitch depth at full scale.
pub(super) const LFO_PITCH_RANGE: f64 = 12.0;
/// Key the filter's key follow pivots on.
pub(super) const KEY_FOLLOW_PIVOT: f64 = 60.0;
/// Lowest cutoff, and the highest as a fraction of the sample rate.
pub(super) const MIN_CUTOFF: f64 = 20.0;
pub(super) const MAX_CUTOFF_RATIO: f64 = 0.45;
/// Resonance 0 to 1 sets state-variable damping from the first to the second.
pub(super) const SVF_DAMPING: (f64, f64) = (1.6, 0.06);
/// Ladder feedback at full resonance (self-oscillation starts near 4).
pub(super) const LADDER_MAX_FEEDBACK: f64 = 3.8;
/// Peak filter boost at the cutoff: the first at resonance 0, plus the second at 1.
pub(super) const PEAK_BOOST: (f64, f64) = (1.0, 3.0);
/// Filter state below this is flushed to zero.
pub(super) const FLUSH: f64 = 1e-20;

/// Gain of one partial in the mix, before the master level.
pub(super) const PARTIAL_GAIN: f64 = 0.5;
/// Unison copies spread across this much of the stereo field.
pub(super) const UNISON_PAN: f64 = 0.7;
/// Analog Feel at full scale: slow pitch drift and a fixed per-note detune
/// in cents, and cutoff drift in octaves. Drift runs between these rates.
pub(super) const DRIFT_CENTS: f64 = 9.0;
pub(super) const STATIC_DETUNE_CENTS: f64 = 7.0;
pub(super) const DRIFT_OCTAVES: f64 = 0.15;
pub(super) const DRIFT_RATE_HZ: (f64, f64) = (0.15, 0.6);
/// Super Saw: detune of the outer saws at Wave Mod 1, in semitones, and the
/// level of the six side saws against the centre one.
pub(super) const SUPER_SAW_DETUNE: f64 = 0.6;
pub(super) const SUPER_SAW_SIDE: f64 = 0.55;
/// Square pulse width spans 50% to this at Wave Mod 1.
pub(super) const MAX_PULSE_WIDTH: f64 = 0.95;
/// Sync at structure amount 1 raises the slave this many semitones.
pub(super) const SYNC_SWEEP: f64 = 24.0;
/// Cross FM index at structure amount 1, in cycles.
pub(super) const FM_INDEX: f64 = 1.5;

/// Generated wave tables: samples per cycle, and harmonics in the lowest
/// band. Each band above halves the harmonics.
pub(super) const TABLE_SIZE: usize = 2_048;
pub(super) const TABLE_HARMONICS: usize = 64;
pub(super) const TABLE_BANDS: usize = 7;
/// Highest harmonic frequency a band may hold, as a fraction of the rate.
pub(super) const TABLE_NYQUIST: f64 = 0.45;

/// Rotary speaker: horn and drum crossover, doppler swing in milliseconds,
/// drum speed against the horn, and the tremolo depth at FX Depth 1.
pub(super) const ROTARY_CROSSOVER_HZ: f64 = 800.0;
pub(super) const ROTARY_SWING_MS: f64 = 0.6;
pub(super) const ROTARY_BASE_MS: f64 = 1.5;
pub(super) const ROTARY_DRUM_RATIO: f64 = 0.85;
pub(super) const ROTARY_TREMOLO: f64 = 0.45;
pub(super) const ROTARY_BUFFER_MS: f64 = 5.0;
