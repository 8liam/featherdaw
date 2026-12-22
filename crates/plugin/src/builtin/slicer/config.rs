//! Loop Slicer constants.

/// Most slices a loop holds, each with its own pitch, fine tune, formant,
/// gain, pan and reverse.
pub const MAX_SLICES: usize = 64;
/// Version written into new blobs.
pub(super) const BLOB_VERSION: u32 = 1;
/// Highest MIDI key.
pub(super) const MAX_KEY: i32 = 127;
/// Voices that can sound at once.
pub(super) const VOICES: usize = 16;
/// Cents in a semitone, for the per-slice fine tune.
pub(super) const CENTS_PER_SEMITONE: f64 = 100.0;
/// A formant warp this close to 1 is skipped.
pub(super) const WARP_UNITY: f64 = 1.0e-6;
/// Fade into the end of every slice, so a cut in the middle of a sound does
/// not click, in milliseconds.
pub(super) const EDGE_FADE_MS: f64 = 1.5;
/// Shortest attack of a slice, whatever its settings, in milliseconds.
pub(super) const MIN_ATTACK_MS: f64 = 1.0;
/// Cut groups; 0 is none.
pub(super) const CUT_GROUPS: f64 = 16.0;
/// A stretch this close to 1 plays the slice as recorded.
pub(super) const STRETCH_UNITY: f64 = 1.0e-6;
/// Length of one stretch grain in milliseconds.
pub(super) const STRETCH_GRAIN_MS: f64 = 40.0;
/// The grain search reaches this fraction of a hop each way.
pub(super) const STRETCH_TOLERANCE_DIVISOR: f64 = 3.0;
/// Starts tried for each grain before the best is refined to a frame. Fixed,
/// so the search costs the same at every sample rate.
pub(super) const STRETCH_CANDIDATES: f64 = 200.0;
/// Frames of a hop compared for each start tried.
pub(super) const STRETCH_MATCH_POINTS: usize = 80;
/// Columns of the loop's waveform in the editor, about one per pixel.
pub(super) const OVERVIEW_COLUMNS: usize = 1_024;
