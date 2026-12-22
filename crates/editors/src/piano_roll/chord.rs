//! Chord shapes for the chord stamp.

use studio_core::Note;

use super::config::MAX_KEY;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChordKind {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
    Sus2,
    Sus4,
    Diminished,
    Augmented,
}

impl ChordKind {
    pub(crate) const ALL: [Self; 9] = [
        Self::Major,
        Self::Minor,
        Self::Dominant7,
        Self::Major7,
        Self::Minor7,
        Self::Sus2,
        Self::Sus4,
        Self::Diminished,
        Self::Augmented,
    ];

    /// Semitones above the root, root first.
    pub(crate) fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Major => "maj",
            Self::Minor => "min",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
        }
    }
}

/// The chord built on `root`, root first. Tones above the top key are dropped.
pub(crate) fn stamp(root: &Note, kind: ChordKind) -> Vec<Note> {
    kind.intervals()
        .iter()
        .filter_map(|interval| root.key.checked_add(*interval))
        .filter(|key| *key <= MAX_KEY)
        .map(|key| Note {
            key,
            ..root.clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteId, Tick};

    fn root(key: u8) -> Note {
        Note {
            id: NoteId(0),
            start: Tick(48),
            length: Tick(24),
            key,
            velocity: 0.7,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        }
    }

    fn keys(kind: ChordKind, key: u8) -> Vec<u8> {
        stamp(&root(key), kind)
            .iter()
            .map(|note| note.key)
            .collect()
    }

    #[test]
    fn chord_intervals_build_the_named_shapes() {
        assert_eq!(keys(ChordKind::Major, 60), [60, 64, 67]);
        assert_eq!(keys(ChordKind::Minor, 60), [60, 63, 67]);
        assert_eq!(keys(ChordKind::Dominant7, 60), [60, 64, 67, 70]);
        assert_eq!(keys(ChordKind::Major7, 60), [60, 64, 67, 71]);
        assert_eq!(keys(ChordKind::Minor7, 57), [57, 60, 64, 67]);
        assert_eq!(keys(ChordKind::Sus2, 62), [62, 64, 69]);
        assert_eq!(keys(ChordKind::Sus4, 62), [62, 67, 69]);
        assert_eq!(keys(ChordKind::Diminished, 59), [59, 62, 65]);
        assert_eq!(keys(ChordKind::Augmented, 60), [60, 64, 68]);
        assert!(ChordKind::ALL.iter().all(|kind| kind.intervals()[0] == 0));
    }

    #[test]
    fn stamp_keeps_timing_and_drops_tones_above_range() {
        let notes = stamp(&root(120), ChordKind::Major7);
        assert_eq!(
            notes.iter().map(|n| n.key).collect::<Vec<_>>(),
            [120, 124, 127]
        );
        assert!(
            notes
                .iter()
                .all(|n| n.start == Tick(48) && n.length == Tick(24))
        );
    }
}
