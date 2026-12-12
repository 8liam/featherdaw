//! The Camelot wheel: keys as numbers 1 to 12 (a step is a fifth) and a
//! letter, A for minor and B for major.

use std::fmt;

use studio_analysis::{KeyEstimate, Mode};

use crate::config::order::{C_MAJOR_NUMBER, FIFTH_STEPS, RELATIVE_MAJOR_SEMITONES, WHEEL};

/// A position on the Camelot wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Camelot {
    /// 1 to 12.
    pub number: u8,
    /// A (minor) or B (major).
    pub minor: bool,
}

impl Camelot {
    /// The wheel position of a key.
    pub fn from_key(key: &KeyEstimate) -> Self {
        let minor = key.mode == Mode::Minor;
        let major_tonic = if minor {
            (key.tonic.0 + RELATIVE_MAJOR_SEMITONES) % WHEEL
        } else {
            key.tonic.0 % WHEEL
        };
        // C major is 8B and each semitone up is seven steps round the wheel.
        let number = (major_tonic * FIFTH_STEPS + C_MAJOR_NUMBER - 1) % WHEEL + 1;
        Self { number, minor }
    }

    /// Steps between two positions: one per number round the wheel, plus
    /// one to change letter. Distance 1 or less mixes harmonically.
    pub fn distance(self, other: Self) -> u8 {
        let apart = self.number.abs_diff(other.number);
        let around = apart.min(WHEEL - apart);
        around + u8::from(self.minor != other.minor)
    }
}

impl fmt::Display for Camelot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = if self.minor { 'A' } else { 'B' };
        write!(f, "{}{letter}", self.number)
    }
}

#[cfg(test)]
mod tests {
    use studio_analysis::PitchClass;

    use super::*;

    fn code(tonic: u8, mode: Mode) -> String {
        let key = KeyEstimate {
            tonic: PitchClass(tonic),
            mode,
            confidence: 1.0,
        };
        Camelot::from_key(&key).to_string()
    }

    #[test]
    fn anchors_match_the_wheel() {
        assert_eq!(code(0, Mode::Major), "8B");
        assert_eq!(code(9, Mode::Minor), "8A");
        assert_eq!(code(7, Mode::Major), "9B");
        assert_eq!(code(4, Mode::Minor), "9A");
        assert_eq!(code(5, Mode::Major), "7B");
        assert_eq!(code(2, Mode::Minor), "7A");
        assert_eq!(code(11, Mode::Major), "1B");
        assert_eq!(code(6, Mode::Major), "2B");
    }

    #[test]
    fn distance_counts_wheel_steps_and_letter() {
        let at = |number, minor| Camelot { number, minor };
        assert_eq!(at(8, false).distance(at(8, false)), 0);
        assert_eq!(at(8, false).distance(at(8, true)), 1);
        assert_eq!(at(12, false).distance(at(1, false)), 1);
        assert_eq!(at(8, false).distance(at(9, true)), 2);
        assert_eq!(at(2, false).distance(at(8, false)), 6);
    }
}
