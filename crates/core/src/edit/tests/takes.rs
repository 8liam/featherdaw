//! Take group edits: stacking passes and choosing the active one.

use super::fixture::{Fixture, fixture, note};
use crate::edit::*;
use crate::error::EditError;
use crate::ids::*;
use crate::project::*;

fn lane(channel: ChannelId, notes: Vec<Note>) -> PatternLane {
    PatternLane { channel, notes }
}

/// Two note passes on the fixture's channel; the first is active, so the
/// pattern holds its notes.
fn note_group(f: &Fixture) -> (Project, TakeGroup) {
    let mut project = f.project.clone();
    let first = vec![f.notes[0].clone(), f.notes[1].clone()];
    let second = vec![f.notes[0].clone(), note(1003, 192)];
    let group = TakeGroup {
        id: TakeGroupId(7001),
        active: 0,
        source: TakeSource::Notes {
            pattern: f.pattern,
            takes: vec![
                NoteTake {
                    lanes: vec![lane(f.channel, first)],
                },
                NoteTake {
                    lanes: vec![lane(f.channel, second)],
                },
            ],
        },
    };
    apply(
        &mut project,
        Edit::AddTakeGroup {
            group: group.clone(),
            index: 0,
        },
    )
    .unwrap();
    (project, group)
}

fn lane_starts(project: &Project, pattern: PatternId, channel: ChannelId) -> Vec<u64> {
    project
        .pattern(pattern)
        .unwrap()
        .lanes
        .iter()
        .find(|lane| lane.channel == channel)
        .map(|lane| lane.notes.iter().map(|note| note.start.0).collect())
        .unwrap_or_default()
}

#[test]
fn selecting_a_note_take_swaps_the_recorded_lanes_and_undoes() {
    let f = fixture();
    let (mut project, group) = note_group(&f);
    let before = project.clone();
    let undo = apply(
        &mut project,
        Edit::SelectTake {
            group: group.id,
            take: 1,
        },
    )
    .unwrap();
    assert_eq!(lane_starts(&project, f.pattern, f.channel), vec![0, 192]);
    assert_eq!(project.takes[0].active, 1);
    let redo = apply(&mut project, undo).unwrap();
    assert_eq!(project, before);
    apply(&mut project, redo).unwrap();
    assert_eq!(lane_starts(&project, f.pattern, f.channel), vec![0, 192]);
}

#[test]
fn edits_to_the_active_take_survive_switching_away_and_back() {
    let f = fixture();
    let (mut project, group) = note_group(&f);
    apply(
        &mut project,
        Edit::AddNotes {
            pattern: f.pattern,
            channel: f.channel,
            notes: vec![note(1004, 300)],
        },
    )
    .unwrap();
    for take in [1, 0] {
        apply(
            &mut project,
            Edit::SelectTake {
                group: group.id,
                take,
            },
        )
        .unwrap();
    }
    assert_eq!(
        lane_starts(&project, f.pattern, f.channel),
        vec![0, 96, 300]
    );
}

#[test]
fn selecting_an_audio_take_mutes_the_other_clips() {
    let f = fixture();
    let mut project = f.project.clone();
    let ids = [f.clips[0].id, f.clips[1].id];
    let group = TakeGroup {
        id: TakeGroupId(7002),
        active: 1,
        source: TakeSource::Audio {
            clips: ids.to_vec(),
        },
    };
    apply(&mut project, Edit::AddTakeGroup { group, index: 0 }).unwrap();
    let before = project.clone();
    let undo = apply(
        &mut project,
        Edit::SelectTake {
            group: TakeGroupId(7002),
            take: 0,
        },
    )
    .unwrap();
    let muted = |project: &Project, id| project.clip(id).unwrap().muted;
    assert!(!muted(&project, ids[0]));
    assert!(muted(&project, ids[1]));
    apply(&mut project, undo).unwrap();
    // Both clips were unmuted by hand, and undo keeps them so.
    assert_eq!(project, before);
}

#[test]
fn undoing_an_audio_take_switch_restores_clips_muted_by_hand() {
    let f = fixture();
    let mut project = f.project.clone();
    let ids = [f.clips[0].id, f.clips[1].id];
    let group = TakeGroup {
        id: TakeGroupId(7003),
        active: 0,
        source: TakeSource::Audio {
            clips: ids.to_vec(),
        },
    };
    apply(&mut project, Edit::AddTakeGroup { group, index: 0 }).unwrap();
    let select = |take| Edit::SelectTake {
        group: TakeGroupId(7003),
        take,
    };
    // Take 0 is active, and its clip and take 1's both play.
    let before = project.clone();
    let undo = apply(&mut project, select(1)).unwrap();
    let redo = apply(&mut project, undo).unwrap();
    assert_eq!(project, before);
    let undo = apply(&mut project, redo).unwrap();
    assert!(project.clip(ids[0]).unwrap().muted);
    apply(&mut project, undo).unwrap();
    assert_eq!(project, before);
}

#[test]
fn take_edits_check_their_targets() {
    let f = fixture();
    let (mut project, group) = note_group(&f);
    assert_eq!(
        apply(
            &mut project,
            Edit::SelectTake {
                group: group.id,
                take: 2,
            },
        ),
        Err(EditError::TakeNotFound(group.id, 2))
    );
    assert_eq!(
        apply(
            &mut project,
            Edit::SelectTake {
                group: TakeGroupId(1),
                take: 0,
            },
        ),
        Err(EditError::TakeGroupNotFound(TakeGroupId(1)))
    );
    assert_eq!(
        apply(&mut project, Edit::AddTakeGroup { group, index: 0 }),
        Err(EditError::DuplicateId(7001))
    );
    let undo = apply(
        &mut project,
        Edit::RemoveTakeGroup {
            id: TakeGroupId(7001),
        },
    )
    .unwrap();
    assert!(project.takes.is_empty());
    apply(&mut project, undo).unwrap();
    assert_eq!(project.takes.len(), 1);
}

#[test]
fn take_groups_round_trip_through_json() {
    let f = fixture();
    let (project, _) = note_group(&f);
    let json = serde_json::to_string(&project).unwrap();
    let loaded: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.takes, project.takes);
    let plain = serde_json::to_string(&f.project).unwrap();
    assert!(!plain.contains("takes"));
}

#[test]
fn selecting_a_take_leaves_lanes_of_deleted_channels_out_of_the_pattern() {
    let f = fixture();
    let (mut project, group) = note_group(&f);
    let start = project.clone();
    let remove = apply(&mut project, Edit::RemoveChannel { id: f.channel }).unwrap();
    let select = apply(
        &mut project,
        Edit::SelectTake {
            group: group.id,
            take: 1,
        },
    )
    .unwrap();
    let pattern = project.pattern(f.pattern).unwrap();
    assert!(pattern.lanes.iter().all(|lane| lane.channel != f.channel));
    apply(&mut project, select).unwrap();
    apply(&mut project, remove).unwrap();
    assert_eq!(project, start);
}
