//! Audio editor constants.

/// Peak a normalize reaches when no target is given, in dBFS.
pub const DEFAULT_NORMALIZE_DB: f32 = 0.0;
/// Most undo steps kept.
pub const HISTORY_STEPS: usize = 64;
/// Most samples (frames times channels) all undo and redo snapshots may
/// hold together, so long files keep fewer steps. 64 Mi samples is 256 MiB.
pub const HISTORY_SAMPLE_BUDGET: usize = 64 * 1024 * 1024;
/// Bits per sample of saved files: 32-bit float keeps edits lossless.
pub const SAVE_BITS: u16 = 32;
/// Extension of the file an edit is written to before it replaces the target.
pub const SAVE_TEMP_EXTENSION: &str = "partial";
/// Extension of saved files.
pub const SAVE_EXTENSION: &str = "wav";
/// Decibels per factor of ten in amplitude.
pub const DB_PER_DECADE: f32 = 20.0;
