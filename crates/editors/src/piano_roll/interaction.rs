//! Piano roll quantization and legato.

use std::collections::HashSet;

use studio_core::{Snap, SnapRound, Tick, TimeSignature};

use crate::shared::snap::snap_tick;
use crate::shared::types::Item;

pub(crate) fn quantize(
    items: Vec<Item>,
    snap: Snap,
    signature: TimeSignature,
    starts_only: bool,
) -> Vec<Item> {
    items
        .into_iter()
        .filter_map(|item| {
            let start = snap_tick(item.start(), snap, signature, SnapRound::Nearest);
            let length = if starts_only {
                item.length()
            } else {
                let end = snap_tick(item.end(), snap, signature, SnapRound::Nearest);
                let cell = snap_tick(Tick(1), snap, signature, SnapRound::Ceil);
                end.saturating_sub(start).max(cell)
            };
            let quantized = item.clone().with_time(start, length);
            (quantized != item).then_some(quantized)
        })
        .collect()
}

pub(crate) fn legato(items: &[Item], selected: &HashSet<u64>) -> Vec<Item> {
    items
        .iter()
        .filter(|item| selected.contains(&item.id()))
        .filter_map(|item| {
            let next = items.partition_point(|next| next.start() <= item.start());
            let length = items.get(next)?.start().saturating_sub(item.start());
            (item.length() != length).then_some(item.clone().with_time(item.start(), length))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Note, NoteId};

    fn note(id: u64, start: u64, length: u64) -> Item {
        Item::Note(Note {
            id: NoteId(id),
            start: Tick(start),
            length: Tick(length),
            key: 60,
            velocity: 1.0,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        })
    }

    #[test]
    fn quantizing_starts_preserves_lengths() {
        let notes = vec![note(1, 23, 5), note(2, 81, 16)];
        assert_eq!(
            quantize(notes.clone(), Snap::Step, TimeSignature::default(), true),
            [note(1, 24, 5), note(2, 72, 16)]
        );
        assert_eq!(
            quantize(notes, Snap::Step, TimeSignature::default(), false),
            [note(1, 24, 24), note(2, 72, 24)]
        );
    }

    #[test]
    fn legato_uses_next_distinct_start_for_a_chord() {
        let notes = [note(1, 0, 4), note(2, 0, 80), note(3, 48, 24)];
        let selected = HashSet::from([1, 2, 3]);
        assert_eq!(legato(&notes, &selected), [note(1, 0, 48), note(2, 0, 48)]);
    }
}
