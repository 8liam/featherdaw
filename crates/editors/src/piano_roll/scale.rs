//! Musical scales: membership and snapping of MIDI keys.

use super::config::{KEYS_PER_OCTAVE, MAX_KEY, NOTE_NAMES};

/// A scale type. `Chromatic` holds every key, so it turns highlighting and snapping off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ScaleKind {
    #[default]
    Chromatic,
    Major,
    Minor,
    Dorian,
    PentatonicMajor,
    PentatonicMinor,
    HarmonicMinor,
}

impl ScaleKind {
    pub(crate) const ALL: [Self; 7] = [
        Self::Chromatic,
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::HarmonicMinor,
    ];

    /// Semitones above the root.
    pub(crate) fn intervals(self) -> &'static [u8] {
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

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Chromatic => "Chromatic (off)",
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Dorian => "Dorian",
            Self::PentatonicMajor => "Pentatonic major",
            Self::PentatonicMinor => "Pentatonic minor",
            Self::HarmonicMinor => "Harmonic minor",
        }
    }
}

/// A root pitch class and a scale type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scale {
    /// Pitch class of the root, 0 (C) to 11 (B).
    pub(crate) root: u8,
    pub(crate) kind: ScaleKind,
}

impl Scale {
    pub(crate) fn active(self) -> bool {
        self.kind != ScaleKind::Chromatic
    }

    pub(crate) fn contains(self, key: u8) -> bool {
        let degree = (key % KEYS_PER_OCTAVE + KEYS_PER_OCTAVE - self.root % KEYS_PER_OCTAVE)
            % KEYS_PER_OCTAVE;
        self.kind.intervals().contains(&degree)
    }

    pub(crate) fn is_root(self, key: u8) -> bool {
        key % KEYS_PER_OCTAVE == self.root % KEYS_PER_OCTAVE
    }

    /// The nearest key in the scale. A tie goes to the lower key.
    pub(crate) fn snap(self, key: u8) -> u8 {
        let key = key.min(MAX_KEY);
        (0..KEYS_PER_OCTAVE)
            .flat_map(|distance| [key.checked_sub(distance), key.checked_add(distance)])
            .flatten()
            .find(|candidate| *candidate <= MAX_KEY && self.contains(*candidate))
            .unwrap_or(key)
    }

    pub(crate) fn label(self) -> String {
        let root = NOTE_NAMES[usize::from(self.root % KEYS_PER_OCTAVE)];
        if self.active() {
            format!("{root} {}", self.kind.label())
        } else {
            self.kind.label().to_owned()
        }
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
        assert_eq!(C_MAJOR.snap(MAX_KEY), MAX_KEY);
        let b_major = Scale {
            root: 11,
            kind: ScaleKind::Major,
        };
        assert_eq!(b_major.snap(0), 1);
        assert!((0..=MAX_KEY).all(|key| b_major.contains(b_major.snap(key))));
    }

    #[test]
    fn labels_name_root_only_when_active() {
        assert_eq!(C_MAJOR.label(), "C Major");
        assert_eq!(Scale::default().label(), "Chromatic (off)");
    }
}
