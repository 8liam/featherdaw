//! Musical scales: membership and snapping of MIDI keys.

use serde::{Deserialize, Serialize};

use crate::config::{KEYS_PER_OCTAVE, MIDI_KEY_MAX};

/// A scale type. `Chromatic` holds every key, so it turns highlighting and snapping off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleKind {
    /// Every key.
    #[default]
    Chromatic,
    /// Ionian.
    Major,
    /// Natural minor (Aeolian).
    Minor,
    /// Minor with a raised sixth.
    Dorian,
    /// Major without the fourth and seventh.
    PentatonicMajor,
    /// Minor without the second and sixth.
    PentatonicMinor,
    /// Minor with a raised seventh.
    HarmonicMinor,
}

impl ScaleKind {
    /// Every scale type, in menu order.
    pub const ALL: [Self; 7] = [
        Self::Chromatic,
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::HarmonicMinor,
    ];

    /// Semitones above the root.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::Major => &[0, 2, 4, 5, 7, 9, 11],
            Self::Minor => &[0, 2, 3, 5, 7, 8, 10],
            Self::Dorian => &[0, 2, 3, 5, 7, 9, 10],
            Self::PentatonicMajor => &[0, 2, 4, 7, 9],
            Self::PentatonicMinor => &[0, 3, 5, 7, 10],
            Self::HarmonicMinor => &[0, 2, 3, 5, 7, 8, 11],
        }
    }
}

/// A root pitch class and a scale type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scale {
    /// Pitch class of the root, 0 (C) to 11 (B).
    pub root: u8,
    /// Scale type.
    pub kind: ScaleKind,
}

impl Scale {
    /// Whether the scale leaves some keys out.
    pub fn active(self) -> bool {
        self.kind != ScaleKind::Chromatic
    }

    /// Whether `key` is in the scale.
    pub fn contains(self, key: u8) -> bool {
        let degree = (key % KEYS_PER_OCTAVE + KEYS_PER_OCTAVE - self.root % KEYS_PER_OCTAVE)
            % KEYS_PER_OCTAVE;
        self.kind.intervals().contains(&degree)
    }

    /// Whether `key` is the root.
    pub fn is_root(self, key: u8) -> bool {
        key % KEYS_PER_OCTAVE == self.root % KEYS_PER_OCTAVE
    }

    /// The nearest key in the scale. A tie goes to the lower key.
    pub fn snap(self, key: u8) -> u8 {
        let key = key.min(MIDI_KEY_MAX);
        (0..KEYS_PER_OCTAVE)
            .flat_map(|distance| [key.checked_sub(distance), key.checked_add(distance)])
            .flatten()
            .find(|candidate| *candidate <= MIDI_KEY_MAX && self.contains(*candidate))
            .unwrap_or(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C_MAJOR: Scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };

    #[test]
    fn membership_follows_root_and_intervals() {
        let in_c: Vec<u8> = (60..72).filter(|key| C_MAJOR.contains(*key)).collect();
        assert_eq!(in_c, [60, 62, 64, 65, 67, 69, 71]);
        let a_minor_pentatonic = Scale {
            root: 9,
            kind: ScaleKind::PentatonicMinor,
        };
        let in_a: Vec<u8> = (57..69)
            .filter(|key| a_minor_pentatonic.contains(*key))
            .collect();
        assert_eq!(in_a, [57, 60, 62, 64, 67]);
        let d_dorian = Scale {
            root: 2,
            kind: ScaleKind::Dorian,
        };
        assert!((0..=127).all(|key| d_dorian.contains(key) == C_MAJOR.contains(key)));
        let harmonic = Scale {
            root: 9,
            kind: ScaleKind::HarmonicMinor,
        };
        assert!(harmonic.contains(68) && !harmonic.contains(67));
        assert!((0..=127).all(|key| Scale::default().contains(key)));
    }

    #[test]
    fn snapping_picks_nearest_and_prefers_lower_on_ties() {
        assert_eq!(C_MAJOR.snap(61), 60);
        assert_eq!(C_MAJOR.snap(63), 62);
        assert_eq!(C_MAJOR.snap(66), 65);
        assert_eq!(C_MAJOR.snap(64), 64);
        let pentatonic = Scale {
            root: 0,
            kind: ScaleKind::PentatonicMajor,
        };
        assert_eq!(pentatonic.snap(65), 64);
        assert_eq!(pentatonic.snap(66), 67);
        assert_eq!(Scale::default().snap(61), 61);
        assert_eq!(C_MAJOR.snap(MIDI_KEY_MAX), MIDI_KEY_MAX);
        let b_major = Scale {
            root: 11,
            kind: ScaleKind::Major,
        };
        assert_eq!(b_major.snap(0), 1);
        assert!((0..=MIDI_KEY_MAX).all(|key| b_major.contains(b_major.snap(key))));
    }
}
