//! Limits behind the critique.

/// Semitones in an octave.
pub(super) const OCTAVE: i32 = 12;
/// Largest melodic interval that counts as a step.
pub(super) const STEP_SEMITONES: i32 = 2;
/// Two notes grind when they overlap for at least this part of a beat.
pub(super) const CLASH_BEATS: f32 = 0.25;
/// Rows of a rhythm grid per beat.
pub(super) const GRID_PER_BEAT: u64 = 4;
/// Notes that start within this part of a grid step sound as one chord.
pub(super) const CHORD_STEP_SHARE: f32 = 0.5;
/// Most clashes reported.
pub(super) const CLASHES_MAX: usize = 6;
/// Profile weights of the scale steps used to guess a key: tonic first, then
/// fifth, third and the rest of the scale.
pub(super) const TONIC_WEIGHT: f32 = 1.6;
pub(super) const FIFTH_WEIGHT: f32 = 1.3;
pub(super) const THIRD_WEIGHT: f32 = 1.2;
pub(super) const SCALE_WEIGHT: f32 = 1.0;
/// What a note outside the scale costs.
pub(super) const OUTSIDE_WEIGHT: f32 = -1.0;
/// Added for a tonic the bass plays first.
pub(super) const FIRST_BASS_BONUS: f32 = 0.15;
