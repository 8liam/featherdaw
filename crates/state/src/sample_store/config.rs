//! Sample store constants.

/// Seconds of a browser preview that is not asked for in full.
pub(crate) const PREVIEW_SECONDS: u32 = 5;
/// Seconds decoded before a short preview starts: its length and room for
/// its fade-out.
pub(crate) const PREVIEW_HEAD_SECONDS: u32 = PREVIEW_SECONDS + 1;
/// Previewed buffers kept so stepping through a folder is instant.
pub(crate) const PREVIEW_CACHE_SIZE: usize = 16;
