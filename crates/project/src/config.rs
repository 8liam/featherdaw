//! Project layer constants.

pub use studio_core::{DEFAULT_BROWSER_WIDTH, DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// Maximum number of undoable edits.
pub const HISTORY_LIMIT: usize = 500;
/// Maximum number of recent project files.
pub const RECENT_FILES_LIMIT: usize = 10;
/// Loudest linear gain of a mixer strip, about +6 dB.
pub const MIXER_VOLUME_MAX: f32 = 2.0;
/// Most loops of a pattern inside one clip that its pattern envelopes
/// follow, so a tiny pattern under a huge clip stays cheap to compile.
pub(crate) const MAX_PATTERN_ENVELOPE_LOOPS: usize = 4096;
pub(crate) const SETTINGS_FILE: &str = "settings.json";
pub(crate) const TEMP_SUFFIX: &str = ".tmp";
/// Fresh temporary names tried before a save gives up.
pub(crate) const TEMP_ATTEMPTS: u32 = 16;
pub(crate) const MIDI_KEY_MAX: u8 = 127;
/// Stretched clip buffers kept after the last song that plays them is gone.
/// The buffers a song plays are kept as long as it is, however many.
pub(crate) const STRETCH_CACHE_IDLE_ENTRIES: usize = 32;
/// Extension of project files.
pub const PROJECT_EXTENSION: &str = "osp";
/// Extension of zipped project packages.
pub const PACKAGE_EXTENSION: &str = "zip";
/// Package folder of audio files: samples, loops, pads and wavetables.
pub(crate) const PACKAGE_AUDIO_DIR: &str = "samples";
/// Package folder of convolver impulse files.
pub(crate) const PACKAGE_IMPULSE_DIR: &str = "impulses";
/// Package folder of Atlas patches. Each SFZ patch gets its own subfolder.
pub(crate) const PACKAGE_PATCH_DIR: &str = "patches";
/// Most bytes a package may unpack to, against zip bombs.
pub(crate) const PACKAGE_MAX_BYTES: u64 = 16 * 1024 * 1024 * 1024;
/// Folder of user templates inside the config directory.
pub(crate) const TEMPLATES_DIR: &str = "templates";
/// Longest template name, in characters.
pub(crate) const TEMPLATE_NAME_MAX: usize = 64;

/// Largest round-trip correction either way, in microseconds.
pub const RECORD_OFFSET_US_RANGE: std::ops::RangeInclusive<i32> = -500_000..=500_000;
