//! Engine constants.

pub use studio_core::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// Capacity of the UI to audio command ring.
pub const COMMAND_QUEUE_CAPACITY: usize = 1024;
/// Slots for replaced songs in the garbage ring.
pub const GARBAGE_SONG_SLOTS: usize = 16;
/// Capacity of the audio to UI garbage ring.
pub const GARBAGE_QUEUE_CAPACITY: usize = studio_core::MAX_VOICES + GARBAGE_SONG_SLOTS;
/// Largest block rendered in one pass.
pub const MAX_BLOCK_FRAMES: usize = 512;
