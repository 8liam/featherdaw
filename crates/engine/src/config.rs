//! Engine constants.

/// Capacity of the UI to audio command ring.
pub const COMMAND_QUEUE_CAPACITY: usize = 1024;
/// Slots for replaced songs in the garbage ring.
pub const GARBAGE_SONG_SLOTS: usize = 16;
/// Capacity of the audio to UI garbage ring.
pub const GARBAGE_QUEUE_CAPACITY: usize = studio_core::MAX_VOICES + GARBAGE_SONG_SLOTS;
/// Largest block rendered in one pass.
pub const MAX_BLOCK_FRAMES: usize = 512;
/// Sample rate requested from the device.
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;
/// Device buffer size requested by default.
pub const DEFAULT_BUFFER_FRAMES: u32 = 256;
