//! Snapshot formatting constants.

/// A step that is on in a lane's step grid.
pub(super) const STEP_ON: char = 'x';
/// A step that is off in a lane's step grid.
pub(super) const STEP_OFF: char = '.';

/// Bars in one section when the playlist has no markers.
pub(super) const SECTION_BLOCK_BARS: u64 = 8;
/// Most used steps listed per lane.
pub(super) const COMMON_STEPS_SHOWN: usize = 4;
/// Lowercase words in a channel name or sample file name that mark a drum.
pub(super) const DRUM_WORDS: &[&str] = &[
    "kick", "snare", "clap", "hat", "hihat", "cymbal", "crash", "ride", "perc", "tom", "rim",
    "shaker", "snap", "drum", "conga", "bongo", "cowbell", "tamb",
];
/// Slice starts are shown to a microsecond.
pub(super) const MICROS_PER_SEC: f64 = 1.0e6;
