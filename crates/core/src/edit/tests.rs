mod fixture;

use std::borrow::Cow;

use fixture::{every_edit, fixture, note};

use super::*;
use crate::config::{MAX_CHANNELS, MAX_EFFECT_SLOTS, labels};
use crate::error::EditError;
use crate::ids::*;
use crate::project::*;
use crate::time::{Bpm, Tick};

#[test]
fn every_edit_is_undone_and_redone_exactly() {
    let f = fixture();
    for edit in every_edit(&f) {
        let mut project = f.project.clone();
        let inverse = apply(&mut project, edit.clone()).unwrap();
        assert_ne!(project, f.project, "no effect: {edit:?}");
        let changed = project.clone();

        let redo = apply(&mut project, inverse).unwrap();
        assert_eq!(project, f.project, "undo of {edit:?}");

        apply(&mut project, redo).unwrap();
        assert_eq!(project, changed, "redo of {edit:?}");
    }
}

#[test]
fn notes_and_clips_stay_sorted() {
    let f = fixture();
    let mut project = f.project.clone();
    apply(
        &mut project,
        Edit::AddNotes {
            pattern: f.pattern,
            channel: f.channel,
            notes: vec![note(1010, 48), note(1009, 48), note(1011, 12)],
        },
    )
    .unwrap();
    let mut late = f.clips[0];
    late.start = Tick(5000);
    apply(&mut project, Edit::ReplaceClips { clips: vec![late] }).unwrap();

    let lane = project.patterns[0].lane(f.channel).unwrap();
    let order: Vec<u64> = lane.notes.iter().map(|n| n.id.0).collect();
    assert_eq!(order, [1001, 1011, 1009, 1010, 1002]);
    let starts: Vec<u64> = project.playlist.clips.iter().map(|c| c.start.0).collect();
    assert_eq!(starts, [768, 5000]);
}

#[test]
fn empty_lanes_are_dropped() {
    let f = fixture();
    let mut project = f.project.clone();
    apply(
        &mut project,
        Edit::RemoveNotes {
            pattern: f.pattern,
            channel: f.channel,
            ids: f.notes.iter().map(|n| n.id).collect(),
        },
    )
    .unwrap();
    assert!(project.patterns[0].lanes.is_empty());
}

#[test]
fn removing_a_channel_removes_its_content() {
    let f = fixture();
    let mut project = f.project.clone();
    apply(&mut project, Edit::RemoveChannel { id: f.channel }).unwrap();
    apply(
        &mut project,
        Edit::RemoveChannel {
            id: f.audio_channel,
        },
    )
    .unwrap();
    assert!(project.patterns[0].lanes.is_empty());
    assert_eq!(project.playlist.clips.len(), 1);
}

#[test]
fn failed_edits_leave_the_project_untouched() {
    let f = fixture();
    let missing_note = Edit::RemoveNotes {
        pattern: f.pattern,
        channel: f.channel,
        ids: vec![f.notes[0].id, NoteId(1)],
    };
    let cases = [
        (missing_note, EditError::NoteNotFound(NoteId(1))),
        (
            Edit::AddClips {
                clips: vec![f.clips[0]],
            },
            EditError::DuplicateId(f.clips[0].id.0),
        ),
        (
            Edit::MoveChannel {
                id: f.channel,
                to: 9,
            },
            EditError::IndexOutOfRange(9),
        ),
        (
            Edit::SetChannel {
                id: f.channel,
                field: ChannelField::MixerTrack(MixerTrackIndex(33)),
            },
            EditError::MixerTrackOutOfRange(MixerTrackIndex(33)),
        ),
        (
            Edit::RemoveSample { id: SampleId(5) },
            EditError::SampleNotFound(SampleId(5)),
        ),
        (
            Edit::Batch {
                label: EditLabel(Cow::Borrowed("Group")),
                edits: vec![
                    Edit::RemoveChannel { id: f.channel },
                    Edit::RemoveChannel { id: f.channel },
                ],
            },
            EditError::ChannelNotFound(f.channel),
        ),
    ];
    for (edit, expected) in cases {
        let mut project = f.project.clone();
        assert_eq!(apply(&mut project, edit), Err(expected));
        assert_eq!(project, f.project);
    }
}

#[test]
fn channel_count_is_limited() {
    let mut project = Project::new_default();
    while project.channels.len() < MAX_CHANNELS {
        let id = project.allocate_channel_id();
        project.channels.push(Channel::sampler(id, "Fill"));
    }
    let edit = Edit::AddChannel {
        channel: Channel::sampler(project.allocate_channel_id(), "Over"),
        index: 0,
    };
    assert_eq!(apply(&mut project, edit), Err(EditError::LimitReached));
}

#[test]
fn labels_come_from_config_or_the_batch() {
    let tempo = Edit::SetTempo { tempo: Bpm(100.0) };
    assert_eq!(tempo.label().0, labels::SET_TEMPO);
    let batch = Edit::Batch {
        label: EditLabel(Cow::Borrowed("Paint steps")),
        edits: vec![tempo],
    };
    assert_eq!(batch.label().0, "Paint steps");
}

#[test]
fn edits_survive_serialization() {
    let f = fixture();
    for edit in every_edit(&f) {
        let json = serde_json::to_string(&edit).unwrap();
        assert_eq!(serde_json::from_str::<Edit>(&json).unwrap(), edit);
    }
}

#[test]
fn effect_and_processor_edits_check_their_targets() {
    let f = fixture();
    let mut project = f.project.clone();
    let full = (0..MAX_EFFECT_SLOTS as u64).map(|id| Edit::AddEffect {
        track: MixerTrackIndex(2),
        slot: EffectSlot::new(
            EffectSlotId(5000 + id),
            studio_plugin::ProcessorConfig::new(studio_plugin::ProcessorId::new("x")),
        ),
        index: 0,
    });
    for edit in full {
        apply(&mut project, edit).unwrap();
    }
    let one_more = Edit::AddEffect {
        track: MixerTrackIndex(2),
        slot: EffectSlot::new(
            EffectSlotId(6000),
            studio_plugin::ProcessorConfig::new(studio_plugin::ProcessorId::new("x")),
        ),
        index: 0,
    };
    assert_eq!(apply(&mut project, one_more), Err(EditError::LimitReached));
    let sampler = ProcessorKey::Channel(f.channel);
    assert_eq!(
        apply(
            &mut project,
            Edit::SetProcessorParam {
                target: sampler,
                param: studio_plugin::ParamId(0),
                value: Some(1.0),
            },
        ),
        Err(EditError::NoProcessor(sampler))
    );
    assert_eq!(
        apply(
            &mut project,
            Edit::RemoveEffect {
                id: EffectSlotId(1)
            }
        ),
        Err(EditError::EffectNotFound(EffectSlotId(1)))
    );
}
