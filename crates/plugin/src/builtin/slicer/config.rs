//! Loop Slicer constants.

/// Most slices a loop holds, each with its own pitch, fine tune, formant,
/// gain, pan and reverse.
pub const MAX_SLICES: usize = 64;
/// Version written into new blobs.
pub(super) const BLOB_VERSION: u32 = 1;
/// Voices that can sound at once.
pub(super) const VOICES: usize = 16;
/// Cents in a semitone, for the per-slice fine tune.
pub(super) const CENTS_PER_SEMITONE: f64 = 100.0;
/// A formant warp this close to 1 is skipped.
pub(super) const WARP_UNITY: f64 = 1.0e-6;
