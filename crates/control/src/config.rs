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
/// Instrument of channels a MIDI import adds when the command names none.
pub const DEFAULT_MIDI_INSTRUMENT: &str = studio_plugin::builtin::SYNTH_ID;
/// Label of an undo step made from several commands.
pub const BATCH_LABEL: &str = "Control batch";
/// Most library search results one query returns.
pub const LIBRARY_SEARCH_LIMIT: usize = 200;
/// Sample rate used to read processor parameter lists.
pub const CATALOG_SAMPLE_RATE: u32 = studio_core::DEFAULT_SAMPLE_RATE;
/// Block size used to read processor parameter lists.
pub const CATALOG_BLOCK_FRAMES: usize = studio_engine::config::MAX_BLOCK_FRAMES;
/// List argument names used in per-entry errors.
pub const NOTES_FIELD: &str = "notes";
/// See `NOTES_FIELD`.
pub const POINTS_FIELD: &str = "points";
/// See `NOTES_FIELD`.
pub const CLIPS_FIELD: &str = "clips";
/// Most valid ids a not-found error lists, the ones closest to the bad id.
pub const NEARBY_IDS_SHOWN: usize = 12;
/// Tool that lists every id, named in not-found errors.
pub const SNAPSHOT_TOOL: &str = "project_snapshot";
/// Processor kind names used in error messages, as `ProcessorKindSpec`
/// serializes them.
pub const KIND_INSTRUMENT: &str = "instrument";
/// See `KIND_INSTRUMENT`.
pub const KIND_EFFECT: &str = "effect";
