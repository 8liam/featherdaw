//! Timeline spans and selection.

use std::collections::HashSet;
use std::ops::Range;

use studio_core::Tick;

use super::types::Item;

pub(super) type Selection = HashSet<u64>;

/// Start times are sorted. Prefix ends keep long items visible after their starts scroll offscreen.
#[derive(Default)]
pub(super) struct Spans {
    prefix_ends: Vec<Tick>,
}

impl Spans {
    pub(super) fn new(items: &[Item]) -> Self {
        Self {
            prefix_ends: items
                .iter()
                .scan(Tick::ZERO, |end, item| {
                    *end = (*end).max(item.end());
                    Some(*end)
                })
                .collect(),
        }
    }

    pub(super) fn candidates(&self, items: &[Item], ticks: Range<Tick>) -> Range<usize> {
        let first = self.prefix_ends.partition_point(|end| *end <= ticks.start);
        let end = items.partition_point(|item| item.start() < ticks.end);
        first.min(end)..end
    }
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
    fn culls_old_and_future_notes_but_keeps_overlapping_notes() {
        let items = [
            note(1, 0, 2),
            note(2, 4, 100),
            note(3, 20, 2),
            note(4, 56, 6),
            note(5, 90, 3),
        ];
        let spans = Spans::new(&items);
        let range = spans.candidates(&items, Tick(50)..Tick(70));
        let visible = items[range]
            .iter()
            .filter(|item| item.end() > Tick(50))
            .map(|item| item.id())
            .collect::<Vec<_>>();
        assert_eq!(visible, vec![2, 4]);
        assert!(spans.candidates(&items, Tick(104)..Tick(120)).is_empty());
    }
}
