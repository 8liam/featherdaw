//! Note transforms: strength quantize, seeded humanize, chop and glue.

use std::collections::BTreeMap;

use studio_core::{Note, Tick};

use super::config::MAX_CHOP_PIECES;

/// Moves each start toward the nearest grid line by `strength` (0 to 100 percent).
/// Lengths stay. Returns only the notes that changed.
pub(crate) fn quantize_strength(notes: &[Note], grid: Tick, strength: u8) -> Vec<Note> {
    if grid.0 <= 1 || strength == 0 {
        return Vec::new();
    }
    let amount = f64::from(strength.min(100)) / 100.0;
    notes
        .iter()
        .filter_map(|note| {
            let start = note.start.0;
            let below = start - start % grid.0;
            let target = if start - below >= grid.0.div_ceil(2) {
                below.saturating_add(grid.0)
            } else {
                below
            };
            let offset = (target as f64 - start as f64) * amount;
            let moved = (start as f64 + offset).round().max(0.0) as u64;
            (moved != start).then_some(Note {
                start: Tick(moved),
                ..*note
            })
        })
        .collect()
}

/// Amounts for humanize.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Humanize {
    /// Largest timing shift either way.
    pub(crate) timing: Tick,
    /// Largest velocity change either way, in percent of full scale.
    pub(crate) velocity: u8,
}

/// Shifts starts and velocities by a random amount per note. The note id
/// and `seed` decide each note's offsets, so the result does not depend on order.
pub(crate) fn humanize(notes: &[Note], amount: Humanize, seed: u64) -> Vec<Note> {
    notes
        .iter()
        .filter_map(|note| {
            let mut random = SplitMix(seed ^ note.id.0.rotate_left(32));
            let shift = (random.signed() * amount.timing.0 as f64).round() as i64;
            let start = note.start.0.saturating_add_signed(shift);
            let change = random.signed() as f32 * f32::from(amount.velocity.min(100)) / 100.0;
            let velocity = (note.velocity + change).clamp(0.0, 1.0);
            let changed = Note {
                start: Tick(start),
                velocity,
                ..*note
            };
            (changed != *note).then_some(changed)
        })
        .collect()
}

/// Splits each note longer than `grid` into `grid`-long pieces from its start.
/// Returns the shortened originals and the new pieces. A note that would need
/// more than `MAX_CHOP_PIECES` pieces stays whole.
pub(crate) fn chop(notes: &[Note], grid: Tick) -> (Vec<Note>, Vec<Note>) {
    let mut shortened = Vec::new();
    let mut pieces = Vec::new();
    if grid.0 <= 1 {
        return (shortened, pieces);
    }
    for note in notes {
        let count = note.length.0.div_ceil(grid.0);
        if !(2..=MAX_CHOP_PIECES).contains(&count) {
            continue;
        }
        shortened.push(Note {
            length: grid,
            ..*note
        });
        let end = note.start.saturating_add(note.length);
        pieces.extend((1..count).map(|index| {
            let start = note.start.saturating_add(Tick(grid.0 * index));
            Note {
                start,
                length: grid.min(end.saturating_sub(start)),
                ..*note
            }
        }));
    }
    (shortened, pieces)
}

/// Merges notes on the same key that touch or overlap into the earliest one.
/// Returns the lengthened notes and the notes merged into them.
pub(crate) fn glue(notes: &[Note]) -> (Vec<Note>, Vec<Note>) {
    let mut by_key: BTreeMap<u8, Vec<Note>> = BTreeMap::new();
    for note in notes {
        by_key.entry(note.key).or_default().push(*note);
    }
    let mut lengthened = Vec::new();
    let mut merged = Vec::new();
    for mut row in by_key.into_values() {
        row.sort_by_key(|note| (note.start, note.id.0));
        let mut notes = row.into_iter();
        let Some(mut current) = notes.next() else {
            continue;
        };
        let mut original = current;
        for next in notes {
            let end = current.start.saturating_add(current.length);
            if next.start <= end {
                let next_end = next.start.saturating_add(next.length);
                current.length = end.max(next_end).saturating_sub(current.start);
                merged.push(next);
            } else {
                if current != original {
                    lengthened.push(current);
                }
                current = next;
                original = next;
            }
        }
        if current != original {
            lengthened.push(current);
        }
    }
    (lengthened, merged)
}

/// splitmix64: small, fast and good enough for musical jitter.
struct SplitMix(u64);

impl SplitMix {
    const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
    const MIX_A: u64 = 0xBF58_476D_1CE4_E5B9;
    const MIX_B: u64 = 0x94D0_49BB_1331_11EB;
    const MANTISSA_BITS: u32 = 53;

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::GAMMA);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(Self::MIX_A);
        z = (z ^ (z >> 27)).wrapping_mul(Self::MIX_B);
        z ^ (z >> 31)
    }

    /// Uniform in -1.0 to 1.0.
    fn signed(&mut self) -> f64 {
        let unit = (self.next() >> (64 - Self::MANTISSA_BITS)) as f64
            / (1_u64 << Self::MANTISSA_BITS) as f64;
        unit * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::NoteId;

    fn note(id: u64, start: u64, length: u64, key: u8) -> Note {
        Note {
            id: NoteId(id),
            start: Tick(start),
            length: Tick(length),
            key,
            velocity: 0.5,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        }
    }

    #[test]
    fn quantize_strength_moves_part_of_the_way() {
        let notes = [note(1, 30, 10, 60), note(2, 40, 10, 60), note(3, 48, 5, 60)];
        let grid = Tick(24);
        let full = quantize_strength(&notes, grid, 100);
        assert_eq!(
            full.iter().map(|n| (n.id.0, n.start.0)).collect::<Vec<_>>(),
            [(1, 24), (2, 48)]
        );
        let half = quantize_strength(&notes, grid, 50);
        assert_eq!(
            half.iter().map(|n| (n.id.0, n.start.0)).collect::<Vec<_>>(),
            [(1, 27), (2, 44)]
        );
        assert!(half.iter().all(|n| n.length == Tick(10)));
        // A start exactly halfway goes to the later line.
        assert_eq!(
            quantize_strength(&[note(4, 12, 1, 60)], grid, 100)[0].start,
            Tick(24)
        );
        // 25% of 3 ticks rounds to 1.
        assert_eq!(
            quantize_strength(&[note(5, 27, 1, 60)], grid, 25)[0].start,
            Tick(26)
        );
        assert!(quantize_strength(&notes, grid, 0).is_empty());
        assert!(quantize_strength(&notes, Tick(1), 100).is_empty());
    }

    #[test]
    fn humanize_is_seeded_bounded_and_order_free() {
        let notes: Vec<_> = (0..64).map(|i| note(i + 1, 100 + i * 24, 12, 60)).collect();
        let amount = Humanize {
            timing: Tick(6),
            velocity: 20,
        };
        let first = humanize(&notes, amount, 7);
        assert_eq!(first, humanize(&notes, amount, 7));
        assert_ne!(first, humanize(&notes, amount, 8));
        let reversed: Vec<_> = notes.iter().rev().copied().collect();
        let mut back = humanize(&reversed, amount, 7);
        back.reverse();
        assert_eq!(first, back);
        for (new, old) in first.iter().zip(&notes) {
            assert!(new.start.0.abs_diff(old.start.0) <= 6);
            assert!((new.velocity - old.velocity).abs() <= 0.2 + f32::EPSILON);
            assert_eq!((new.length, new.key), (old.length, old.key));
        }
        assert!(
            first
                .iter()
                .any(|n| n.start != Tick(100 + (n.id.0 - 1) * 24))
        );
    }

    #[test]
    fn chop_splits_into_grid_pieces_and_keeps_the_tail() {
        let (shortened, pieces) = chop(&[note(1, 10, 60, 60), note(2, 0, 24, 62)], Tick(24));
        assert_eq!(
            shortened,
            [Note {
                length: Tick(24),
                ..note(1, 10, 60, 60)
            }]
        );
        assert_eq!(
            pieces
                .iter()
                .map(|n| (n.start.0, n.length.0, n.key))
                .collect::<Vec<_>>(),
            [(34, 24, 60), (58, 12, 60)]
        );
        let (shortened, pieces) = chop(&[note(3, 0, 24 * (MAX_CHOP_PIECES + 1), 60)], Tick(24));
        assert!(shortened.is_empty() && pieces.is_empty());
        let (shortened, pieces) = chop(&[note(4, 0, 100, 60)], Tick(1));
        assert!(shortened.is_empty() && pieces.is_empty());
    }

    #[test]
    fn glue_merges_touching_and_overlapping_notes_per_key() {
        let notes = [
            note(1, 0, 24, 60),
            note(2, 24, 24, 60),
            note(3, 40, 30, 60),
            note(4, 80, 10, 60),
            note(5, 24, 24, 62),
            note(6, 90, 6, 60),
        ];
        let (lengthened, merged) = glue(&notes);
        assert_eq!(
            lengthened
                .iter()
                .map(|n| (n.id.0, n.start.0, n.length.0))
                .collect::<Vec<_>>(),
            [(1, 0, 70), (4, 80, 16)]
        );
        assert_eq!(merged.iter().map(|n| n.id.0).collect::<Vec<_>>(), [2, 3, 6]);
        let (lengthened, merged) = glue(&[note(7, 0, 10, 60), note(8, 11, 10, 60)]);
        assert!(lengthened.is_empty() && merged.is_empty());
    }

    #[test]
    fn humanize_saturates_at_zero_and_clamps_velocity() {
        let mut edge = note(1, 0, 12, 60);
        edge.velocity = 1.0;
        let amount = Humanize {
            timing: Tick(1_000),
            velocity: 100,
        };
        for seed in 0..32 {
            for changed in humanize(&[edge], amount, seed) {
                assert!((0.0..=1.0).contains(&changed.velocity));
            }
        }
        assert!(
            humanize(
                &[edge],
                Humanize {
                    timing: Tick(0),
                    velocity: 0
                },
                3
            )
            .is_empty()
        );
    }
}
