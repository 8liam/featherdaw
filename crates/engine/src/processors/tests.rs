use studio_plugin::NoteGlide;
use studio_plugin::config::MAX_EVENTS_PER_BLOCK;
use studio_plugin::{EventKind, ParamId};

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
    rack.note_on(1, 10, 60, 1.0, 0.0, Some(100), NoteGlide::Off, 0.0, None);
    rack.note_on(2, 10, 62, 1.0, 0.0, Some(600), NoteGlide::Off, 0.0, None);
    rack.advance_held(10, 200);
    assert_eq!(offs(&rack), [(1, 110)]);
    rack.finish_block();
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
    rack.note_on(0, 0, 60, 1.0, 0.0, Some(100), NoteGlide::Off, 0.0, None);
    rack.stretch(2.0);
    assert_eq!(rack.held[0].remaining, 200);
    rack.release_held();
    assert!(rack.held.is_empty());
    assert_eq!(offs(&rack), [(0, 0)]);
}

#[test]
fn saturation_reserves_note_offs_in_the_rack_and_each_processor() {
    let mut rack = ProcessorRack::new(48_000, 512);
    rack.note_on(0, 0, 60, 1.0, 0.0, Some(10), NoteGlide::Off, 0.0, None);
    rack.note_on(0, 0, 62, 1.0, 0.0, None, NoteGlide::Off, 0.0, None);
    for slot in 0..10 {
        for _ in 0..MAX_EVENTS_PER_BLOCK {
            rack.set_param(slot, ParamId(0), 0.5);
        }
    }
    assert!(rack.dropped > 0);
    assert_eq!(rack.pending.len(), rack.pending.capacity() - 2);
    rack.note_off(0, 62);
    rack.advance_held(0, 512);
    assert!(rack.held.is_empty());
    assert_eq!(offs(&rack), [(0, 0), (0, 10)]);
    assert_eq!(rack.pending.len(), rack.pending.capacity());
    assert_eq!(
        rack.pending.iter().filter(|(slot, _)| *slot == 0).count(),
        MAX_EVENTS_PER_BLOCK
    );
}

#[test]
fn scheduled_note_offs_carry_the_release_velocity() {
    let mut rack = ProcessorRack::new(48_000, 512);
    rack.note_on(0, 0, 60, 1.0, 0.25, Some(10), NoteGlide::Off, 0.0, None);
    rack.advance_held(0, 512);
    let release = rack.pending.iter().find_map(|(_, event)| match event.kind {
        EventKind::NoteOff(note) => Some(note.velocity),
        _ => None,
    });
    assert_eq!(release, Some(0.25));
}

#[test]
fn scheduled_note_ons_carry_the_fine_pitch() {
    let mut rack = ProcessorRack::new(48_000, 512);
    rack.note_on(0, 0, 60, 1.0, 0.0, Some(10), NoteGlide::Off, 35.0, None);
    rack.note_on(1, 0, 62, 1.0, 0.0, None, NoteGlide::Off, -20.0, None);
    let pitches: Vec<(u32, f32)> = rack
        .pending
        .iter()
        .filter_map(|(slot, event)| match event.kind {
            EventKind::NoteOn(note) => Some((*slot, note.fine_pitch)),
            _ => None,
        })
        .collect();
    assert_eq!(pitches, [(0, 35.0), (1, -20.0)]);
}
