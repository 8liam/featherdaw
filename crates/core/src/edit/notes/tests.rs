#![allow(clippy::panic, reason = "test")]

use super::*;
use crate::{ChannelId, Edit, Note, NoteExpression, NoteId, PatternId, Tick};

fn note(id: u64, start: u64, length: u64, key: u8) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(start),
        length: Tick(length),
        key,
        velocity: 0.5,
        pan: 0.0,
        muted: false,
        expr: NoteExpression::default(),
    }
}

fn run(notes: &[Note], op: NoteOp) -> NoteChanges {
    transform_notes(notes, notes, &op)
}

fn quantize(parts: QuantizeParts, strength: u8, swing: u8) -> NoteOp {
    NoteOp::Quantize {
        grid: Tick(24),
        parts,
        strength,
        swing,
    }
}

fn times(notes: &[Note]) -> Vec<(u64, u64, u64)> {
    notes
        .iter()
        .map(|n| (n.id.0, n.start.0, n.length.0))
        .collect()
}

#[test]
fn quantize_strength_moves_part_of_the_way() {
    let notes = [note(1, 30, 10, 60), note(2, 40, 10, 60), note(3, 48, 5, 60)];
    let full = run(&notes, quantize(QuantizeParts::Start, 100, 0)).replaced;
    assert_eq!(times(&full), [(1, 24, 10), (2, 48, 10)]);
    let half = run(&notes, quantize(QuantizeParts::Start, 50, 0)).replaced;
    assert_eq!(times(&half), [(1, 27, 10), (2, 44, 10)]);
    // A start exactly halfway goes to the later line.
    let tie = run(
        &[note(4, 12, 1, 60)],
        quantize(QuantizeParts::Start, 100, 0),
    );
    assert_eq!(tie.replaced[0].start, Tick(24));
    // 25% of 3 ticks rounds to 1.
    let quarter = run(&[note(5, 27, 1, 60)], quantize(QuantizeParts::Start, 25, 0));
    assert_eq!(quarter.replaced[0].start, Tick(26));
    assert!(run(&notes, quantize(QuantizeParts::Start, 0, 0)).is_empty());
    let fine = NoteOp::Quantize {
        grid: Tick(1),
        parts: QuantizeParts::Start,
        strength: 100,
        swing: 0,
    };
    assert!(run(&notes, fine).is_empty());
}

#[test]
fn quantize_ends_lengths_and_swing() {
    let notes = [note(1, 0, 30, 60), note(2, 24, 5, 62)];
    let ends = run(&notes, quantize(QuantizeParts::End, 100, 0)).replaced;
    // A short note's end goes to the next line after its start, not onto it.
    assert_eq!(times(&ends), [(1, 0, 24), (2, 24, 24)]);
    let lengths = run(
        &[note(3, 5, 40, 60)],
        quantize(QuantizeParts::Length, 100, 0),
    );
    assert_eq!(times(&lengths.replaced), [(3, 5, 48)]);
    let both = run(
        &[note(4, 22, 40, 60)],
        quantize(QuantizeParts::StartEnd, 100, 0),
    );
    assert_eq!(times(&both.replaced), [(4, 24, 48)]);
    // Full swing moves odd lines half a cell later.
    let swung = run(
        &[note(5, 30, 4, 60)],
        quantize(QuantizeParts::Start, 100, 100),
    );
    assert_eq!(swung.replaced[0].start, Tick(36));
    let even = run(
        &[note(6, 50, 4, 60)],
        quantize(QuantizeParts::Start, 100, 100),
    );
    assert_eq!(even.replaced[0].start, Tick(48));
}

#[test]
fn humanize_is_seeded_bounded_and_order_free() {
    let notes: Vec<_> = (0..64).map(|i| note(i + 1, 100 + i * 24, 12, 60)).collect();
    let amount = HumanizeAmount {
        timing: Tick(6),
        velocity: 0.2,
        pan: 0.5,
        fine_pitch: 30.0,
    };
    let op = |seed| NoteOp::Humanize { amount, seed };
    let first = run(&notes, op(7)).replaced;
    assert_eq!(first, run(&notes, op(7)).replaced);
    assert_ne!(first, run(&notes, op(8)).replaced);
    let reversed: Vec<_> = notes.iter().rev().cloned().collect();
    let mut back = run(&reversed, op(7)).replaced;
    back.reverse();
    assert_eq!(first, back);
    for (new, old) in first.iter().zip(&notes) {
        assert!(new.start.0.abs_diff(old.start.0) <= 6);
        assert!((new.velocity - old.velocity).abs() <= 0.2 + f32::EPSILON);
        assert!(new.pan.abs() <= 0.5 + f32::EPSILON);
        assert!(new.expr.fine_pitch.abs() <= 30.0 + f32::EPSILON);
        assert_eq!((new.length, new.key), (old.length, old.key));
    }
    assert!(first.iter().any(|n| n.pan != 0.0));
    assert!(first.iter().any(|n| n.expr.fine_pitch != 0.0));
    let still = NoteOp::Humanize {
        amount: HumanizeAmount::default(),
        seed: 3,
    };
    assert!(run(&notes, still).is_empty());
}

#[test]
fn chop_by_grid_and_by_pattern() {
    let changes = run(
        &[note(1, 10, 60, 60), note(2, 0, 24, 62)],
        NoteOp::Chop {
            lengths: vec![Tick(24)],
        },
    );
    assert_eq!(times(&changes.replaced), [(1, 10, 24)]);
    assert_eq!(
        changes
            .added
            .iter()
            .map(|n| (n.start.0, n.length.0, n.key))
            .collect::<Vec<_>>(),
        [(34, 24, 60), (58, 12, 60)]
    );
    let pattern = run(
        &[note(3, 0, 96, 60)],
        NoteOp::Chop {
            lengths: vec![Tick(18), Tick(18), Tick(12)],
        },
    );
    assert_eq!(
        pattern
            .added
            .iter()
            .map(|n| (n.start.0, n.length.0))
            .collect::<Vec<_>>(),
        [(18, 18), (36, 12), (48, 18), (66, 18), (84, 12)]
    );
    let huge = note(4, 0, 24 * (crate::MAX_NOTE_PIECES + 1), 60);
    let grid = |ticks| NoteOp::Chop {
        lengths: vec![Tick(ticks)],
    };
    assert!(run(&[huge], grid(24)).is_empty());
    assert!(run(&[note(5, 0, 100, 60)], grid(1)).is_empty());
    assert!(run(&[note(6, 0, 100, 60)], NoteOp::Chop { lengths: vec![] }).is_empty());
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
    let changes = run(&notes, NoteOp::Glue);
    assert_eq!(times(&changes.replaced), [(1, 0, 70), (4, 80, 16)]);
    assert_eq!(changes.removed, [NoteId(2), NoteId(3), NoteId(6)]);
    assert!(run(&[note(7, 0, 10, 60), note(8, 11, 10, 60)], NoteOp::Glue).is_empty());
}

#[test]
fn strum_curves_time_and_velocity_and_keeps_ends() {
    let chord = [note(1, 0, 96, 67), note(2, 0, 96, 60), note(3, 0, 96, 64)];
    let strum = |tension, velocity, direction| NoteOp::Strum {
        time: Tick(24),
        tension,
        velocity,
        direction,
    };
    let up = run(&chord, strum(0.0, 0.0, NoteDirection::Up)).replaced;
    assert_eq!(
        times(&up),
        [(3, 12, 84), (1, 24, 72)],
        "the lowest note stays"
    );
    let down = run(&chord, strum(0.0, 0.0, NoteDirection::Down)).replaced;
    assert_eq!(times(&down), [(3, 12, 84), (2, 24, 72)]);
    // Tension 1 bends the middle delay to a sixteenth of the time.
    let tense = run(&chord, strum(1.0, 0.0, NoteDirection::Up)).replaced;
    assert_eq!(tense[0].start, Tick(2));
    let softer = run(&chord, strum(0.0, -0.5, NoteDirection::Up)).replaced;
    assert!((softer[1].velocity - 0.25).abs() < 1e-6);
    let single = [note(4, 0, 96, 60), note(5, 96, 96, 60), note(6, 96, 96, 64)];
    let changed = run(&single, strum(0.0, 0.0, NoteDirection::Up)).replaced;
    assert_eq!(times(&changed), [(6, 120, 72)]);
}

#[test]
fn arpeggiate_plays_chords_in_turn() {
    let chord = [note(1, 0, 96, 64), note(2, 0, 96, 60), note(3, 0, 48, 67)];
    let arp = |direction, octaves| NoteOp::Arpeggiate {
        step: Tick(24),
        gate: 50,
        direction,
        octaves,
    };
    let up = run(&chord, arp(NoteDirection::Up, 1));
    assert_eq!(up.removed.len(), 3);
    let keys = |changes: &NoteChanges| changes.added.iter().map(|n| n.key).collect::<Vec<_>>();
    assert_eq!(keys(&up), [60, 64, 67, 60]);
    assert!(up.added.iter().all(|n| n.length == Tick(12)));
    assert_eq!(
        up.added.iter().map(|n| n.start.0).collect::<Vec<_>>(),
        [0, 24, 48, 72]
    );
    let bounce = run(&chord, arp(NoteDirection::UpDown, 2));
    assert_eq!(bounce.added.len(), 4);
    let long: Vec<_> = chord
        .iter()
        .map(|n| Note {
            length: Tick(240),
            ..n.clone()
        })
        .collect();
    let bounce = run(&long, arp(NoteDirection::UpDown, 2));
    assert_eq!(keys(&bounce), [60, 64, 67, 72, 76, 79, 76, 72, 67, 64]);
    let down = run(&long, arp(NoteDirection::DownUp, 1));
    assert_eq!(keys(&down)[..5], [67, 64, 60, 64, 67]);
    // A single note only arpeggiates over more than one octave.
    assert!(run(&[note(4, 0, 96, 60)], arp(NoteDirection::Up, 1)).is_empty());
    let octaves = run(&[note(5, 0, 48, 60)], arp(NoteDirection::Up, 2));
    assert_eq!(keys(&octaves), [60, 72]);
}

#[test]
fn legato_reaches_the_next_start_in_the_lane() {
    let lane = [
        note(1, 0, 10, 60),
        note(2, 0, 10, 64),
        note(3, 48, 10, 60),
        note(4, 96, 10, 60),
    ];
    let changed = transform_notes(&lane, &lane[..2], &NoteOp::Legato).replaced;
    assert_eq!(times(&changed), [(1, 0, 48), (2, 0, 48)]);
    let last = transform_notes(&lane, &lane[3..], &NoteOp::Legato);
    assert!(last.is_empty());
}

#[test]
fn flip_mirrors_time_and_pitch() {
    let notes = [note(1, 0, 24, 60), note(2, 48, 48, 67)];
    let time = run(
        &notes,
        NoteOp::Flip {
            axis: FlipAxis::Time,
        },
    );
    assert_eq!(times(&time.replaced), [(1, 72, 24), (2, 0, 48)]);
    let pitch = run(
        &notes,
        NoteOp::Flip {
            axis: FlipAxis::Pitch,
        },
    );
    assert_eq!(
        pitch.replaced.iter().map(|n| n.key).collect::<Vec<_>>(),
        [67, 60]
    );
}

#[test]
fn scale_snap_and_limit() {
    let notes = [note(1, 0, 24, 61), note(2, 0, 24, 62), note(3, 0, 24, 30)];
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    let snapped = run(&notes, NoteOp::SnapToScale { scale }).replaced;
    assert_eq!(
        snapped.iter().map(|n| (n.id.0, n.key)).collect::<Vec<_>>(),
        [(1, 60), (3, 29)]
    );
    let mut loud = note(4, 0, 24, 90);
    loud.velocity = 0.95;
    let limited = run(
        &[notes[0].clone(), notes[2].clone(), loud],
        NoteOp::Limit {
            keys: Some((48, 72)),
            velocity: Some((0.6, 0.8)),
        },
    )
    .replaced;
    assert_eq!(
        limited
            .iter()
            .map(|n| (n.id.0, n.key, n.velocity))
            .collect::<Vec<_>>(),
        [(1, 61, 0.6), (3, 54, 0.6), (4, 66, 0.8)]
    );
    let narrow = run(
        &[note(5, 0, 24, 70)],
        NoteOp::Limit {
            keys: Some((60, 62)),
            velocity: None,
        },
    );
    assert_eq!(narrow.replaced[0].key, 60);
}

#[test]
fn filters_select_by_key_velocity_and_parity() {
    let mut notes: Vec<_> = (0..6)
        .map(|i| note(i + 1, i * 24, 12, 60 + i as u8))
        .collect();
    notes.push(note(7, 24, 12, 50));
    notes[0].velocity = 0.9;
    let ids = |filter| {
        filter_notes(&notes, &filter)
            .iter()
            .map(|n| n.id.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(NoteFilter {
            keys: Some((62, 64)),
            ..NoteFilter::default()
        }),
        [3, 4, 5]
    );
    assert_eq!(
        ids(NoteFilter {
            velocity: Some((0.8, 1.0)),
            ..NoteFilter::default()
        }),
        [1]
    );
    assert_eq!(
        ids(NoteFilter {
            parity: Some(Parity::Odd),
            ..NoteFilter::default()
        }),
        [1, 3, 5]
    );
    assert_eq!(
        ids(NoteFilter {
            parity: Some(Parity::Even),
            ..NoteFilter::default()
        }),
        [2, 4, 6, 7]
    );
}

#[test]
fn edits_replace_remove_then_add_with_fresh_ids() {
    let changes = NoteChanges {
        replaced: vec![note(1, 0, 24, 60)],
        added: vec![note(0, 24, 24, 60)],
        removed: vec![NoteId(2)],
    };
    let mut next = 10;
    let edits = note_change_edits(PatternId(1), ChannelId(2), changes, || {
        next += 1;
        NoteId(next)
    });
    assert!(matches!(edits[0], Edit::ReplaceNotes { .. }));
    assert!(matches!(edits[1], Edit::RemoveNotes { .. }));
    let Edit::AddNotes { notes, .. } = &edits[2] else {
        panic!("{edits:?}");
    };
    assert_eq!(notes[0].id, NoteId(11));
    assert!(
        note_change_edits(PatternId(1), ChannelId(2), NoteChanges::default(), || {
            NoteId(0)
        })
        .is_empty()
    );
}
