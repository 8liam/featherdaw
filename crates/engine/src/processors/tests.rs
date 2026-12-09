use studio_plugin::EventKind;

use super::rack::ProcessorRack;

fn offs(rack: &ProcessorRack) -> Vec<(u32, u32)> {
    rack.pending
        .iter()
        .filter(|(_, event)| matches!(event.kind, EventKind::NoteOff(_)))
        .map(|(slot, event)| (*slot, event.offset))
        .collect()
}

#[test]
fn note_offs_land_inside_the_segment_where_they_fall() {
    let mut rack = ProcessorRack::new(48_000, 512);
    rack.note_on(1, 10, 60, 1.0, Some(100));
    rack.note_on(2, 10, 62, 1.0, Some(600));
    rack.advance_held(10, 200);
    assert_eq!(offs(&rack), [(1, 110)]);
    rack.pending.clear();
    // 400 frames left: not in the next 302 frames of this block.
    rack.advance_held(210, 302);
    assert!(offs(&rack).is_empty());
    rack.advance_held(0, 98);
    assert!(offs(&rack).is_empty());
    rack.release_due(98);
    assert_eq!(offs(&rack), [(2, 98)]);
}

#[test]
fn tempo_changes_stretch_held_notes_and_stop_releases_them() {
    let mut rack = ProcessorRack::new(48_000, 512);
    rack.note_on(0, 0, 60, 1.0, Some(100));
    rack.stretch(2.0);
    assert_eq!(rack.held[0].remaining, 200);
    rack.release_held();
    assert!(rack.held.is_empty());
    assert_eq!(offs(&rack), [(0, 0)]);
}

#[test]
fn full_queues_drop_instead_of_growing() {
    let mut rack = ProcessorRack::new(48_000, 512);
    let capacity = rack.pending.capacity();
    for _ in 0..capacity + 10 {
        rack.note_off(0, 60);
    }
    assert_eq!(rack.pending.len(), capacity);
    assert_eq!(rack.pending.capacity(), capacity);
    assert_eq!(rack.dropped, 10);
}
