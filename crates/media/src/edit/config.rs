//! Audio editor constants.

/// Peak a normalize reaches when no target is given, in dBFS.
pub const DEFAULT_NORMALIZE_DB: f32 = 0.0;
/// Most undo steps kept.
pub const HISTORY_STEPS: usize = 64;
/// Most samples (frames times channels) all undo and redo snapshots may
/// hold together. A step keeps only the frames it changed, so this limits
/// edits over the whole of a long file: 256 Mi samples is 1 GiB, four such
/// steps for ten minutes of 48 kHz stereo.
pub const HISTORY_SAMPLE_BUDGET: usize = 256 * 1024 * 1024;
/// Bits per sample of saved files: 32-bit float keeps edits lossless.
pub const SAVE_BITS: u16 = 32;
/// Extension of the file an edit is written to before it replaces the target.
pub const SAVE_TEMP_EXTENSION: &str = "partial";
/// Extension of saved files.
pub const SAVE_EXTENSION: &str = "wav";
/// Decibels per factor of ten in amplitude.
pub const DB_PER_DECADE: f32 = 20.0;
/// Folder beside the project file that edited samples are saved in.
pub const SAMPLES_DIR: &str = "Samples";
/// Added to the source name for the edited copy.
pub const EDITED_SUFFIX: &str = " edit";
/// Most numbered names tried for an unused output file.
pub const MAX_NAME_TRIES: usize = 999;
/// How far a position moves to reach a zero crossing, in seconds.
pub const ZERO_SNAP_SECONDS: f64 = 0.01;

/// Frames per noise reduction window.
pub const NOISE_WINDOW: usize = 2048;
/// Frames between noise reduction windows: 75 % overlap.
pub const NOISE_HOP: usize = NOISE_WINDOW / 4;
/// Noise reduction, from 0 (off) to 1, when none is given.
pub const DEFAULT_NOISE_AMOUNT: f32 = 0.7;
/// How far noise drops at an amount of 1, in dB.
pub const NOISE_FLOOR_DB: f32 = 36.0;
/// How many times the noise power is subtracted. Single bins of steady
/// noise swing well above their mean; 4 covers 98 % of them, which keeps
/// stray tones out of the result.
pub const NOISE_OVERSUBTRACTION: f32 = 4.0;
/// Share of its gain a bin keeps from one window to the next, so tails
/// fade out instead of stopping.
pub const NOISE_RELEASE: f32 = 0.6;

/// Transform length for harmonic and percussive isolation in seconds,
/// rounded up to a power of two frames.
pub const ISOLATE_FRAME_SECS: f32 = 0.04;
/// Transform frames over each sample.
pub const ISOLATE_OVERLAP: usize = 4;
/// Frames and bins either side the isolation medians reach.
pub const ISOLATE_RADIUS: usize = 8;
