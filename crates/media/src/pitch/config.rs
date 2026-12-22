//! Pitch editor constants.

/// Time between pitch analyses, in seconds.
pub(super) const HOP_SECONDS: f64 = 0.005;
/// Pitch range looked for, in Hz: a low bass voice to a high soprano.
pub(super) const VOICE_LOW_HZ: f64 = 60.0;
pub(super) const VOICE_HIGH_HZ: f64 = 1_400.0;
/// Level the loudest sample is scaled to before detection, so quiet
/// recordings are heard too.
pub(super) const DETECT_PEAK: f32 = 0.9;
/// Audio with no sample above this has no pitch.
pub(super) const SILENT_PEAK: f32 = 1.0e-5;
/// Frames quieter than this share of the loudest frame are unvoiced.
pub(super) const VOICED_LEVEL: f32 = 0.01;
/// Frames of the median filter that removes single wrong pitches.
pub(super) const MEDIAN_FRAMES: usize = 5;
/// Gaps in the pitch up to this long are bridged.
pub(super) const BRIDGE_SECONDS: f64 = 0.025;
/// Shortest stretch of pitch that counts as sung.
pub(super) const MIN_RUN_SECONDS: f64 = 0.045;

/// Shortest note detected, split off or stretched to.
pub const MIN_NOTE_SECONDS: f64 = 0.03;
/// Notes shorter than this join the note beside them while detecting.
pub(super) const MERGE_SECONDS: f64 = 0.06;
/// A last step up to this long may be a note's release rather than a note.
pub(super) const RELEASE_SECONDS: f64 = 0.2;
/// It is one when its pitch is lower and the level of its last quarter is
/// under this share of its first: the voice sags as it fades out, where a
/// sung step holds its level until it stops.
pub(super) const RELEASE_FADE: f32 = 0.5;
/// Cost of changing the note, in semitones held for a second. Vibrato and
/// scoops cost less than two changes, so they stay in one note.
pub(super) const CHANGE_COST: f64 = 0.06;
/// Most one frame may pull towards another note, in semitones.
pub(super) const PULL_MAX: f32 = 2.0;
/// Pitches at least this far from their note, in semitones, are folded by
/// an octave when that lands them near it.
pub(super) const OCTAVE_ERROR: f32 = 7.0;
/// How near a folded pitch must land, in semitones.
pub(super) const OCTAVE_FIT: f32 = 2.0;
/// Share of a note cut from each end before its centre is measured, so
/// scoops do not count.
pub(super) const CENTER_TRIM: f32 = 0.15;
/// Window that separates drift from vibrato: about one slow vibrato cycle.
pub(super) const DRIFT_SECONDS: f64 = 0.22;

/// Highest MIDI key.
pub const KEY_MAX: f32 = 127.0;
/// Most drift or vibrato kept: 2 doubles it.
pub const AMOUNT_MAX: f32 = 2.0;
/// Largest formant shift either way, in semitones.
pub const FORMANT_MAX: f32 = 12.0;
/// Note gain range, in dB.
pub const GAIN_DB_MIN: f32 = -60.0;
/// See `GAIN_DB_MIN`.
pub const GAIN_DB_MAX: f32 = 24.0;
/// Glide between touching notes when none is set, in milliseconds.
pub use studio_core::PITCH_TRANSITION_MS_DEFAULT as TRANSITION_MS_DEFAULT;
/// Longest glide between notes.
pub const TRANSITION_MS_MAX: f32 = 500.0;
/// Longest file the editor opens, so analysis and undo stay in memory.
pub const MAX_FILE_SECONDS: f64 = 900.0;
/// Quietest velocity of an exported note.
pub(super) const VELOCITY_MIN: f32 = 0.2;

/// Distance between grains where nothing is sung, in seconds.
pub(super) const UNVOICED_SECONDS: f64 = 0.008;
/// How far the next period may differ from the detected one.
pub(super) const PERIOD_SEARCH: f64 = 0.08;
/// Time factors this close to one play unvoiced audio straight through.
pub(super) const UNITY_RATE: f64 = 1.0e-6;
/// Most an unvoiced grain may move to line up with its source again, as a
/// share of the grain distance.
pub(super) const RESYNC: f64 = 0.5;

/// Zero crossings each side of the interpolation kernel.
pub(super) const SINC_CROSSINGS: usize = 12;
/// Table steps per zero crossing.
pub(super) const SINC_STEPS: usize = 512;
/// Positions this close to a frame read it directly.
pub(super) const ON_FRAME: f64 = 1.0e-6;

/// Semitones in an octave.
pub(super) const OCTAVE: f64 = 12.0;
/// Frequency of `REFERENCE_KEY`, in Hz.
pub(super) const REFERENCE_HZ: f64 = 440.0;
/// MIDI key of A4.
pub(super) const REFERENCE_KEY: f64 = 69.0;
/// Milliseconds in a second.
pub(super) const MS_PER_SECOND: f64 = 1_000.0;

/// Added to the source name of a render.
pub(super) const RENDER_SUFFIX: &str = " tuned";
/// Most numbered names tried for an unused output file.
pub(super) const MAX_NAME_TRIES: usize = 9_999;
