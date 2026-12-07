//! Helper constants.

/// Command line flag: start playing.
pub(super) const PLAY_FLAG: &str = "--play";
/// Command line flag: song mode.
pub(super) const SONG_FLAG: &str = "--song";
/// Command line flag: frame time overlay.
pub(super) const OVERLAY_FLAG: &str = "--debug-overlay";
/// Marks a flag.
pub(super) const FLAG_PREFIX: &str = "--";
/// Between a file name and its version number.
pub(super) const VERSION_SEPARATOR: char = '_';
/// Number given to the first new version.
pub(super) const FIRST_VERSION: u32 = 2;
