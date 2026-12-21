//! Workspace state constants.

pub(crate) const INITIAL_METRONOME: bool = false;

/// Bars a count-in lasts until the user picks another length.
pub const DEFAULT_COUNT_IN_BARS: u8 = 1;
/// Shortest and longest count-in, in bars.
pub const COUNT_IN_BARS_RANGE: std::ops::RangeInclusive<u8> = 1..=4;
