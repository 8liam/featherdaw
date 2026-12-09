//! Synth constants.

/// Registry id.
pub const SYNTH_ID: &str = "openstudio.synth";
/// Menu name.
pub(super) const NAME: &str = "Synth";
/// Maker shown for built-ins.
pub(super) const VENDOR: &str = "openstudio";

/// Voices sounding at once. A new note beyond this steals the oldest.
pub(super) const VOICES: usize = 16;
/// MIDI key of A4.
pub(super) const A4_KEY: f64 = 69.0;
/// Frequency of A4.
pub(super) const A4_HZ: f64 = 440.0;
/// Semitones in an octave.
pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Highest filter cutoff as a share of the sample rate, below Nyquist.
pub(super) const MAX_CUTOFF_RATIO: f64 = 0.45;
/// Filter damping at zero and full resonance (2.0 is no resonance).
pub(super) const DAMPING_MIN_RESONANCE: f64 = 2.0;
pub(super) const DAMPING_MAX_RESONANCE: f64 = 0.05;
/// Milliseconds in a second.
pub(super) const MS_PER_SECOND: f64 = 1_000.0;
/// Shortest envelope segment, so no segment divides by zero.
pub(super) const MIN_SEGMENT_FRAMES: f64 = 1.0;

/// Parameter ids. Saved in projects: never renumber.
pub(super) const WAVE: u32 = 0;
pub(super) const ATTACK: u32 = 1;
pub(super) const DECAY: u32 = 2;
pub(super) const SUSTAIN: u32 = 3;
pub(super) const RELEASE: u32 = 4;
pub(super) const CUTOFF: u32 = 5;
pub(super) const RESONANCE: u32 = 6;
pub(super) const GAIN: u32 = 7;

/// Parameter names.
pub(super) const WAVE_NAME: &str = "Wave";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const SUSTAIN_NAME: &str = "Sustain";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const CUTOFF_NAME: &str = "Cutoff";
pub(super) const RESONANCE_NAME: &str = "Resonance";
pub(super) const GAIN_NAME: &str = "Gain";
/// Wave choices, in value order.
pub(super) const WAVE_LABELS: [&str; 3] = ["Saw", "Square", "Sine"];

/// Ranges and defaults.
pub(super) const ATTACK_RANGE: (f64, f64) = (0.5, 5_000.0);
pub(super) const ATTACK_DEFAULT: f64 = 5.0;
pub(super) const DECAY_RANGE: (f64, f64) = (1.0, 5_000.0);
pub(super) const DECAY_DEFAULT: f64 = 250.0;
pub(super) const SUSTAIN_DEFAULT: f64 = 0.7;
pub(super) const RELEASE_RANGE: (f64, f64) = (1.0, 10_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 200.0;
pub(super) const CUTOFF_RANGE: (f64, f64) = (20.0, 20_000.0);
pub(super) const CUTOFF_DEFAULT: f64 = 4_000.0;
pub(super) const RESONANCE_DEFAULT: f64 = 0.2;
pub(super) const GAIN_RANGE: (f64, f64) = (-48.0, 6.0);
pub(super) const GAIN_DEFAULT: f64 = -9.0;
/// Range of percent parameters.
pub(super) const UNIT_RANGE: (f64, f64) = (0.0, 1.0);
/// Sample rate assumed until `prepare` is called.
pub(super) const DEFAULT_RATE: u32 = 48_000;
