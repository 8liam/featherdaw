use studio_core::time::ticks_per_step;
use studio_core::{ChannelId, Note, NoteId, Pattern, PatternId, PatternLane, Tick};

use super::*;

fn step_note(id: u64, step: u64) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(step * ticks_per_step().0),
        length: ticks_per_step(),
        key: 64,
        velocity: 1.0,
        pan: 0.0,
        muted: false,
        expr: Default::default(),
    }
}

fn melody_note(id: u64) -> Note {
    Note {
        length: Tick(ticks_per_step().0 * 4),
        ..step_note(id, 0)
    }
}

fn pattern(lanes: Vec<PatternLane>) -> Pattern {
    Pattern {
        lanes,
        ..Pattern::numbered(PatternId(1), 1)
    }
}

fn lane(channel: u32, notes: Vec<Note>) -> PatternLane {
    PatternLane {
        channel: ChannelId(channel),
        notes,
    }
}

#[test]
fn step_preview_accepts_mixed_velocities_and_overlapping_step_hits() {
    let step = ticks_per_step();
    let hit = step_note(1, 0);
    let soft = Note {
        id: NoteId(2),
        start: step,
        velocity: 0.3,
        ..hit.clone()
    };
    let double = Note {
        id: NoteId(3),
        velocity: 0.6,
        ..soft.clone()
    };
    assert!(plain_lane(&[hit.clone(), soft.clone(), double]));
    // The graph editor's note and shift lanes pitch and delay steps.
    assert!(plain_lane(&[
        hit.clone(),
        Note {
            key: 65,
            ..soft.clone()
        }
    ]));
    assert!(plain_lane(&[
        hit.clone(),
        Note {
            start: Tick(step.0 + 1),
            ..soft.clone()
        }
    ]));
    // Two keys on one step are a chord, not a step.
    assert!(!plain_lane(&[
        hit.clone(),
        Note {
            key: 65,
            ..hit.clone()
        }
    ]));
    assert!(!plain_lane(&[
        hit.clone(),
        Note {
            length: Tick(1),
            ..soft.clone()
        }
    ]));
}

#[test]
fn empty_or_step_only_patterns_open_the_channel_rack() {
    let empty = pattern(Vec::new());
    assert_eq!(
        pattern_editor(&empty, Some(ChannelId(1)), false),
        Some(PatternEditor::ChannelRack)
    );
    let steps = pattern(vec![lane(1, vec![step_note(1, 0), step_note(2, 4)])]);
    assert_eq!(
        pattern_editor(&steps, Some(ChannelId(1)), false),
        Some(PatternEditor::ChannelRack)
    );
}

#[test]
fn piano_roll_notes_open_the_piano_roll_on_the_first_melodic_channel() {
    let mixed = pattern(vec![
        lane(1, vec![step_note(1, 0)]),
        lane(2, vec![melody_note(2)]),
        lane(3, vec![melody_note(3)]),
    ]);
    assert_eq!(
        pattern_editor(&mixed, Some(ChannelId(1)), false),
        Some(PatternEditor::PianoRoll(ChannelId(2)))
    );
    assert_eq!(
        pattern_editor(&mixed, Some(ChannelId(3)), false),
        Some(PatternEditor::PianoRoll(ChannelId(3)))
    );
}

#[test]
fn alternate_opens_the_other_editor() {
    let melodic = pattern(vec![lane(2, vec![melody_note(1)])]);
    assert_eq!(
        pattern_editor(&melodic, Some(ChannelId(2)), true),
        Some(PatternEditor::ChannelRack)
    );
    let empty = pattern(Vec::new());
    assert_eq!(
        pattern_editor(&empty, Some(ChannelId(4)), true),
        Some(PatternEditor::PianoRoll(ChannelId(4)))
    );
    assert_eq!(pattern_editor(&empty, None, true), None);
}

#[test]
fn edit_patterns_in_forces_one_editor() {
    let melodic = pattern(vec![lane(2, vec![melody_note(1)])]);
    let empty = pattern(Vec::new());
    let rack = PatternEditTarget::ChannelRack;
    let piano = PatternEditTarget::PianoRoll;
    assert_eq!(
        pattern_editor_in(&melodic, Some(ChannelId(1)), false, rack),
        Some(PatternEditor::ChannelRack)
    );
    assert_eq!(
        pattern_editor_in(&melodic, Some(ChannelId(1)), true, rack),
        Some(PatternEditor::PianoRoll(ChannelId(2)))
    );
    assert_eq!(
        pattern_editor_in(&empty, Some(ChannelId(4)), false, piano),
        Some(PatternEditor::PianoRoll(ChannelId(4)))
    );
    assert_eq!(
        pattern_editor_in(&melodic, Some(ChannelId(1)), false, piano),
        Some(PatternEditor::PianoRoll(ChannelId(2)))
    );
    assert_eq!(
        pattern_editor_in(&melodic, Some(ChannelId(1)), true, piano),
        Some(PatternEditor::ChannelRack)
    );
    assert_eq!(
        pattern_editor_in(
            &empty,
            Some(ChannelId(4)),
            false,
            PatternEditTarget::Automatic
        ),
        pattern_editor(&empty, Some(ChannelId(4)), false)
    );
}
