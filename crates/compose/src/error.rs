//! Errors from composing helpers.

use thiserror::Error;

/// Why a composing helper rejected its input.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ComposeError {
    /// Not a note name such as `C#`, `Bb` or `F#3`.
    #[error("invalid note name: {0}")]
    InvalidNoteName(String),
    /// Not a roman numeral chord such as `ii7` or `bVII`.
    #[error("invalid roman numeral: {0}")]
    InvalidNumeral(String),
    /// The progression held no chords.
    #[error("empty progression")]
    EmptyProgression,
    /// A key left the MIDI range.
    #[error("key {0} is outside 0..=127")]
    KeyOutOfRange(i32),
    /// The low key is above the high key, or the high key is past 127.
    #[error("invalid key range {low}..={high}")]
    InvalidRange {
        /// Requested lowest key.
        low: u8,
        /// Requested highest key.
        high: u8,
    },
    /// The notes do not fit between the two keys.
    #[error("key range {low}..={high} is too narrow")]
    RangeTooNarrow {
        /// Requested lowest key.
        low: u8,
        /// Requested highest key.
        high: u8,
    },
    /// A count is zero or above its limit.
    #[error("{what} must be 1..={max}")]
    OutOfBounds {
        /// Name of the field.
        what: &'static str,
        /// Largest accepted value.
        max: u64,
    },
    /// A value is outside what the field accepts.
    #[error("{what} must be {expected}")]
    InvalidValue {
        /// Name of the field.
        what: &'static str,
        /// What it accepts.
        expected: &'static str,
    },
}
