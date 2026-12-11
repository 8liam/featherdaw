mod fixture;

use std::borrow::Cow;

use fixture::{every_edit, fixture, note};

use super::*;
use crate::config::{MAX_CHANNELS, MAX_EFFECT_SLOTS, MIXER_SEND_LEVEL_MAX, labels};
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
            Edit::MovePattern {
                id: f.pattern,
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

fn send(to: u16, level: f32) -> MixerSend {
    MixerSend {
        to: MixerTrackIndex(to),
        level,
    }
}

fn set_sends(track: u16, sends: Vec<MixerSend>) -> Edit {
    Edit::SetMixerSends {
        index: MixerTrackIndex(track),
        sends,
    }
}

fn route(track: u16, to: u16) -> Edit {
    Edit::SetMixerTrack {
        index: MixerTrackIndex(track),
        field: MixerTrackField::RouteTo(MixerTrackIndex(to)),
    }
}

#[test]
fn sends_are_sorted_and_undo_restores_them() {
    let mut project = Project::new_default();
    let inverse = apply(&mut project, set_sends(1, vec![send(4, 0.5), send(2, 1.0)])).unwrap();
    let targets: Vec<u16> = project.mixer.tracks[1]
        .sends
        .iter()
        .map(|s| s.to.0)
        .collect();
    assert_eq!(targets, [2, 4]);
    apply(&mut project, inverse).unwrap();
    assert_eq!(project, Project::new_default());
}

#[test]
fn routing_loops_are_rejected_and_leave_the_project_unchanged() {
    let mut project = Project::new_default();
    apply(&mut project, route(1, 2)).unwrap();
    apply(&mut project, set_sends(2, vec![send(3, 1.0)])).unwrap();
    let before = project.clone();

    // 3 -> 1 -> 2 -> 3 through a send, and the same loop closed by a route.
    let cases = [
        set_sends(3, vec![send(1, 1.0)]),
        route(3, 1),
        route(2, 1),
        route(1, 1),
    ];
    for edit in cases {
        assert!(
            matches!(
                apply(&mut project, edit.clone()),
                Err(EditError::MixerCycle(_))
            ),
            "{edit:?}"
        );
        assert_eq!(project, before);
    }
    assert!(!project.can_send(MixerTrackIndex(3), MixerTrackIndex(1)));
    assert!(!project.can_route(MixerTrackIndex(3), MixerTrackIndex(2)));
    assert!(project.can_send(MixerTrackIndex(1), MixerTrackIndex(3)));
}

#[test]
fn invalid_sends_are_rejected() {
    let mut project = Project::new_default();
    let cases = [
        set_sends(0, vec![send(1, 1.0)]),
        set_sends(1, vec![send(1, 1.0)]),
        set_sends(1, vec![send(2, 1.0), send(2, 0.5)]),
        set_sends(1, vec![send(2, -0.1)]),
        set_sends(1, vec![send(2, f32::NAN)]),
        set_sends(1, vec![send(2, MIXER_SEND_LEVEL_MAX + 1.0)]),
    ];
    for edit in cases {
        assert!(
            matches!(
                apply(&mut project, edit.clone()),
                Err(EditError::InvalidSend(_))
            ),
            "{edit:?}"
        );
    }
    assert_eq!(
        apply(&mut project, set_sends(1, vec![send(99, 1.0)])),
        Err(EditError::MixerTrackOutOfRange(MixerTrackIndex(99)))
    );
    assert_eq!(project, Project::new_default());
}

#[test]
fn a_batch_may_pass_through_a_loop_but_not_end_in_one() {
    let mut project = Project::new_default();
    apply(&mut project, route(1, 2)).unwrap();
    let before = project.clone();
    let batch = |edits| Edit::Batch {
        label: EditLabel(Cow::Borrowed("Swap")),
        edits,
    };
    // 2 -> 1 loops until 1 moves to master.
    apply(&mut project, batch(vec![route(2, 1), route(1, 0)])).unwrap();
    assert_eq!(project.mixer.tracks[2].route_to, MixerTrackIndex(1));
    let mut looped = before.clone();
    assert!(matches!(
        apply(&mut looped, batch(vec![route(2, 3), route(3, 1)])),
        Err(EditError::MixerCycle(_))
    ));
    assert_eq!(looped, before);
}

#[test]
fn invalid_time_signatures_are_rejected() {
    let mut project = Project::new_default();
    for (numerator, denominator) in [(0, 4), (4, 3), (4, 0)] {
        let signature = crate::time::TimeSignature {
            numerator,
            denominator,
        };
        assert_eq!(
            apply(&mut project, Edit::SetTimeSignature { signature }),
            Err(EditError::InvalidTimeSignature)
        );
    }
    assert_eq!(project, Project::new_default());
}
