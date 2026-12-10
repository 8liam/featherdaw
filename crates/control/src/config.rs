//! Crate-wide constants.

/// Highest MIDI key.
pub const MIDI_KEY_MAX: u8 = 127;
/// Velocity of a note or step when the command gives none.
pub const DEFAULT_VELOCITY: f32 = 0.8;
/// Most steps one `set_steps` command may address.
pub const MAX_STEPS: usize = 4_096;
/// Most notes one `write_notes` command may add.
pub const MAX_NOTES_PER_COMMAND: usize = 100_000;
/// Fewest points an automation envelope needs.
pub const MIN_AUTOMATION_POINTS: usize = 2;
/// Name of a new automation envelope when the command gives none.
pub const DEFAULT_AUTOMATION_NAME: &str = "Automation";
/// Label of an undo step made from several commands.
pub const BATCH_LABEL: &str = "Control batch";
/// Most library search results one query returns.
pub const LIBRARY_SEARCH_LIMIT: usize = 200;
/// Sample rate used to read processor parameter lists.
pub const CATALOG_SAMPLE_RATE: u32 = studio_core::DEFAULT_SAMPLE_RATE;
/// Block size used to read processor parameter lists.
pub const CATALOG_BLOCK_FRAMES: usize = studio_engine::config::MAX_BLOCK_FRAMES;
