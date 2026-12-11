//! Loop Slicer constants.

/// Most slices a loop holds, each with its own pitch, gain, pan and reverse.
pub const MAX_SLICES: usize = 64;
/// Version written into new blobs.
pub(super) const BLOB_VERSION: u32 = 1;
/// Voices that can sound at once.
pub(super) const VOICES: usize = 16;
