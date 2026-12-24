use studio_core::Tick;

use super::*;
use crate::note::{ComposedNote, Glide};
use crate::theory::{PitchClass, ScaleKind};

const METER: Meter = Meter {
    beat: 96,
    bar: 384,
    length: 768,
};

fn note(start: u64, length: u64, key: u8) -> ComposedNote {
    ComposedNote {
        start: Tick(start),
        length: Tick(length),
        key,
        velocity: 0.8,
        glide: Glide::Off,
    }
}

fn lane(role: LaneRole, notes: Vec<ComposedNote>) -> Lane {
    Lane { role, notes }
}

#[test]
fn a_grid_shows_starts_holds_and_rests() {
    let notes = [note(0, 48, 60), note(120, 24, 62), note(384, 384, 60)];
    let read = rhythm(&notes, METER);
    assert_eq!(read.grid, ["x-...x..........", "x---------------"]);
    assert!((read.off_beat - 1.0 / 3.0).abs() < 1e-6);
    assert!((read.rest_share - 13.0 / 32.0).abs() < 1e-6);
    assert_eq!(read.repeated_bars, 0.0);
}

#[test]
fn a_copied_bar_counts_as_repeated() {
    let notes = [note(0, 48, 60), note(384, 24, 60)];
    assert_eq!(rhythm(&notes, METER).repeated_bars, 0.5);
}

#[test]
fn a_contour_follows_the_top_of_chords() {
    let notes = [
        note(0, 48, 48),
        note(0, 48, 60),
        note(96, 48, 62),
        note(192, 48, 64),
        note(384, 48, 72),
    ];
    let read = contour(&notes, METER).unwrap();
    assert_eq!(read.range, (48, 72));
    assert_eq!(read.voices, 2);
    assert_eq!(read.intervals, "+2 +2 | +8");
    assert_eq!(read.longest_run, 2);
    assert!(contour(&[], METER).is_none());
}

#[test]
fn a_run_that_turns_starts_again() {
    let keys = [60, 62, 64, 62, 60, 59, 57];
    let notes: Vec<_> = (0..)
        .zip(keys)
        .map(|(i, key)| note(i * 48, 48, key))
        .collect();
    assert_eq!(contour(&notes, METER).unwrap().longest_run, 4);
}

#[test]
fn semitones_that_sound_together_clash() {
    let lanes = [
        lane(LaneRole::Melodic, vec![note(0, 384, 60)]),
        lane(LaneRole::Bass, vec![note(96, 192, 47)]),
        lane(LaneRole::Drum, vec![note(0, 384, 61)]),
        lane(LaneRole::Melodic, vec![note(0, 12, 59)]),
    ];
    let found = clashes(&lanes, METER);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (
            found[0].key_a,
            found[0].key_b,
            found[0].start,
            found[0].ticks
        ),
        (60, 47, 96, 192)
    );
}

#[test]
fn a_seventh_chord_is_a_choice() {
    let lanes = [
        lane(LaneRole::Melodic, vec![note(0, 384, 60), note(0, 384, 71)]),
        lane(LaneRole::Melodic, vec![note(0, 384, 59)]),
    ];
    assert!(clashes(&lanes, METER).is_empty());
}

#[test]
fn glides_may_overlap_the_note_they_bend() {
    let mut slide = note(192, 96, 55);
    slide.glide = Glide::Slide;
    let notes = [note(0, 384, 48), slide];
    assert!(overlaps(&notes, METER).is_empty());
    let plain = [note(0, 384, 48), note(192, 96, 55)];
    assert_eq!(overlaps(&plain, METER), [192]);
}

#[test]
fn a_minor_loop_reads_as_its_key() {
    let lanes = [
        lane(
            LaneRole::Melodic,
            [57, 60, 64, 65, 62, 59, 57]
                .map(|key| note(0, 96, key))
                .into(),
        ),
        lane(LaneRole::Bass, vec![note(0, 384, 33), note(384, 384, 29)]),
    ];
    let key = guess_key(&lanes).unwrap();
    assert_eq!(
        (key.root, key.scale),
        (PitchClass::new(9), ScaleKind::Minor)
    );
    assert!(guess_key(&[]).is_none());
}
