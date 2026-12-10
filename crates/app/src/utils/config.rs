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

/// Fuzzy score of each matched character.
pub(super) const FUZZY_MATCH: i32 = 16;
/// Extra score when a match follows the previous one directly.
pub(super) const FUZZY_CONSECUTIVE: i32 = 24;
/// Extra score when a match starts a word.
pub(super) const FUZZY_WORD_START: i32 = 32;
/// Extra score when the text starts with the query.
pub(super) const FUZZY_PREFIX: i32 = 96;
/// Extra score when the query appears unbroken in the text.
pub(super) const FUZZY_SUBSTRING: i32 = 48;
/// Lost per skipped character between two matches.
pub(super) const FUZZY_GAP: i32 = 2;
/// Lost per character of text, so shorter labels win ties.
pub(super) const FUZZY_LENGTH: i32 = 1;
/// Characters after which a new word starts.
pub(super) const FUZZY_SEPARATORS: [char; 7] = [' ', '>', '-', '_', '/', '.', '('];
