//! Note groups: FL's Shift+G groups the selected notes so a click on one
//! selects them all; Alt+G ungroups them.

use studio_core::Note;

use crate::shared::types::Item;

/// `selected` in one new group, numbered past every group in `lane`.
/// Fewer than two notes make no group. Returns only the notes that changed.
pub(crate) fn group(lane: &[Item], selected: &[Note]) -> Vec<Note> {
    if selected.len() < 2 {
        return Vec::new();
    }
    let next = lane
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => note.expr.group,
            Item::Clip { .. } => None,
        })
        .max()
        .map_or(0, |last| last.saturating_add(1));
    selected
        .iter()
        .map(|note| {
            let mut grouped = note.clone();
            grouped.expr.group = Some(next);
            grouped
        })
        .collect()
}

/// `selected` with no group. Returns only the notes that changed.
pub(crate) fn ungroup(selected: &[Note]) -> Vec<Note> {
    selected
        .iter()
        .filter(|note| note.expr.group.is_some())
        .map(|note| {
            let mut loose = note.clone();
            loose.expr.group = None;
            loose
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteExpression, NoteId, Tick};

    fn note(id: u64, group: Option<u32>) -> Note {
        Note {
            id: NoteId(id),
            start: Tick(id * 96),
            length: Tick(96),
            key: 60,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: NoteExpression {
                group,
                ..NoteExpression::default()
            },
        }
    }

    #[test]
    fn grouping_takes_a_number_past_the_lane_groups() {
        let lane = [note(1, Some(4)), note(2, None), note(3, None)].map(Item::Note);
        let grouped = group(&lane, &[note(2, None), note(3, None)]);
        assert_eq!(grouped.len(), 2);
        assert!(grouped.iter().all(|n| n.expr.group == Some(5)));
        assert!(
            group(&lane, &[note(2, None)]).is_empty(),
            "one note is no group"
        );
    }

    #[test]
    fn ungrouping_clears_only_grouped_notes() {
        let loose = ungroup(&[note(1, Some(0)), note(2, None)]);
        assert_eq!(loose.len(), 1);
        assert_eq!(loose[0].expr.group, None);
    }
}
