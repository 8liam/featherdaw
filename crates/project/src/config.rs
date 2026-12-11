//! Project layer constants.

pub use studio_core::{DEFAULT_BROWSER_WIDTH, DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// Maximum number of undoable edits.
pub const HISTORY_LIMIT: usize = 500;
/// Maximum number of recent project files.
pub const RECENT_FILES_LIMIT: usize = 10;
/// Loudest linear gain of a mixer strip, about +6 dB.
pub const MIXER_VOLUME_MAX: f32 = 2.0;
pub(crate) const SETTINGS_FILE: &str = "settings.json";
pub(crate) const TEMP_SUFFIX: &str = ".tmp";
/// Fresh temporary names tried before a save gives up.
pub(crate) const TEMP_ATTEMPTS: u32 = 16;
pub(crate) const MIDI_KEY_MAX: u8 = 127;
/// Stretched clip buffers kept between compiles.
pub(crate) const STRETCH_CACHE_ENTRIES: usize = 32;
