//! Library constants.

/// Extensions recognized by the sample browser, grouped by format.
pub const AUDIO_EXTENSIONS: [(&[&str], crate::AudioFormat); 5] = [
    (&["wav", "wave"], crate::AudioFormat::Wav),
    (&["aif", "aiff"], crate::AudioFormat::Aiff),
    (&["flac"], crate::AudioFormat::Flac),
    (&["mp3"], crate::AudioFormat::Mp3),
    (&["ogg"], crate::AudioFormat::Ogg),
];
/// Entries sent together to the index.
pub const SCAN_BATCH_SIZE: usize = 500;
/// Maximum number of configured roots.
pub const MAX_LIBRARY_FOLDERS: usize = 64;
/// Maximum matches displayed in the browser.
pub const SEARCH_RESULT_LIMIT: usize = 2_000;

/// Extension of a project file, without the dot.
pub const PROJECT_EXTENSION: &str = "osp";
/// Project file extensions the browser lists and opens: FeatherDAW's own
/// and FL Studio's, which opens as an untitled import.
pub const PROJECT_EXTENSIONS: [&str; 2] = [PROJECT_EXTENSION, "flp"];
/// Recently used files kept in the browser.
pub const MAX_RECENT: usize = 20;
/// Locations kept in the browser's back and forward history, each way.
pub const MAX_BROWSE_HISTORY: usize = 100;
/// Starred files kept in the browser.
pub const MAX_FAVORITES: usize = 1_000;

pub(crate) const PATH_SEPARATOR: char = '/';
pub(crate) const CONFIG_FILE: &str = "library.json";
pub(crate) const LISTS_FILE: &str = "browser-lists.json";
pub(crate) const LISTS_VERSION: u32 = 1;
pub(crate) const CONFIG_VERSION: u32 = 1;
