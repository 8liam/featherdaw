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

pub(crate) const CONFIG_FILE: &str = "library.json";
pub(crate) const CONFIG_VERSION: u32 = 1;
