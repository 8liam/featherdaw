mod fixture;
mod takes;

use std::borrow::Cow;

use fixture::{every_edit, fixture, note};

use super::*;
use crate::config::{MAX_CHANNELS, MAX_EFFECT_SLOTS, MIXER_SEND_LEVEL_MAX, labels};
use crate::controller::*;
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
fn removing_a_pattern_removes_its_envelopes_and_undo_restores_them() {
    let f = fixture();
    let mut project = f.project.clone();
    let target = crate::AutomationTarget::Channel {
        channel: f.channel,
        param: crate::ChannelAutomation::Volume,
    };
    let envelope = |id: u32, pattern: Option<PatternId>| crate::Automation {
        pattern,
        ..crate::Automation::flat(AutomationId(id), "Env", target, 0.5, Tick(96))
    };
    let edits = [
        envelope(7001, Some(f.pattern)),
        envelope(7002, None),
        envelope(7003, Some(f.pattern)),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, automation)| Edit::AddAutomation { automation, index })
    .collect();
    apply(
        &mut project,
        Edit::Batch {
            label: EditLabel(Cow::Borrowed(labels::ADD_AUTOMATION)),
            edits,
        },
    )
    .unwrap();
    let before = project.clone();
    let undo = apply(&mut project, Edit::RemovePattern { id: f.pattern }).unwrap();
    let left: Vec<_> = project.automation.iter().map(|a| a.id).collect();
    assert_eq!(left, [AutomationId(7002)]);
    apply(&mut project, undo).unwrap();
    assert_eq!(project, before);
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

#[test]
fn controller_edits_check_ranges_sources_and_targets() {
    let mut project = Project::new_default();
    let id = project.allocate_controller_id();
    let controller = Controller::peak(id, "Peak", MixerTrackIndex(1));
    apply(
        &mut project,
        Edit::AddController {
            controller: controller.clone(),
            index: 0,
        },
    )
    .unwrap();
    let before = project.clone();
    let tempo = crate::automation::AutomationTarget::Tempo;
    for (field, error) in [
        (
            ControllerField::Source(MixerTrackIndex(999)),
            EditError::MixerTrackOutOfRange(MixerTrackIndex(999)),
        ),
        (ControllerField::Base(1.5), EditError::InvalidController),
        (
            ControllerField::Volume(f32::NAN),
            EditError::InvalidController,
        ),
        (
            ControllerField::ReleaseMs(-1.0),
            EditError::InvalidController,
        ),
        (
            ControllerField::Targets(vec![TargetLink::full(tempo), TargetLink::full(tempo)]),
            EditError::InvalidController,
        ),
        (
            ControllerField::Targets(vec![TargetLink {
                output: 1,
                ..TargetLink::full(tempo)
            }]),
            EditError::InvalidController,
        ),
        (
            ControllerField::Lfo(Lfo {
                speed_hz: 0.0,
                ..Lfo::default()
            }),
            EditError::InvalidController,
        ),
        (
            ControllerField::Kind(ControllerKind::Formula(FormulaSettings {
                expression: "1 +".to_owned(),
                ..FormulaSettings::default()
            })),
            EditError::InvalidController,
        ),
    ] {
        assert_eq!(
            apply(&mut project, Edit::SetController { id, field }),
            Err(error)
        );
        assert_eq!(project, before);
    }
    assert_eq!(
        apply(
            &mut project,
            Edit::AddController {
                controller,
                index: 0
            }
        ),
        Err(EditError::DuplicateId(u64::from(id.0)))
    );
    assert_eq!(
        apply(
            &mut project,
            Edit::RemoveController {
                id: ControllerId(9)
            }
        ),
        Err(EditError::ControllerNotFound(ControllerId(9)))
    );
}

#[test]
fn peak_output_follows_base_volume_and_tension() {
    let mut peak = PeakSettings::new(MixerTrackIndex(1));
    assert_eq!(peak.output(0.0), 0.0);
    assert_eq!(peak.output(1.0), 1.0);
    assert!((peak.output(0.5) - 0.5).abs() < 1e-6);
    peak.base = 1.0;
    peak.volume = -1.0;
    assert_eq!(peak.output(1.0), 0.0);
    peak.base = 0.0;
    peak.volume = 1.0;
    peak.tension = 1.0;
    assert!(peak.output(0.5) < 0.1, "{}", peak.output(0.5));
}

#[test]
fn peak_settings_reject_other_kinds_and_xy_links_take_two_outputs() {
    let mut project = Project::new_default();
    let id = project.allocate_controller_id();
    let mut xy = Controller::new(id, "XY", ControllerKind::Xy(XySettings::default()));
    let tempo = crate::automation::AutomationTarget::Tempo;
    xy.targets.push(TargetLink {
        output: 1,
        min: 0.2,
        max: 0.8,
        ..TargetLink::full(tempo)
    });
    apply(
        &mut project,
        Edit::AddController {
            controller: xy,
            index: 0,
        },
    )
    .unwrap();
    assert_eq!(
        apply(
            &mut project,
            Edit::SetController {
                id,
                field: ControllerField::Base(0.5)
            }
        ),
        Err(EditError::InvalidController)
    );
    // A keyboard controller also has two outputs, so the link survives;
    // a formula has one, so it does not.
    let keyboard = ControllerKind::Keyboard(KeyboardSettings::new(project.channels[0].id));
    apply(
        &mut project,
        Edit::SetController {
            id,
            field: ControllerField::Kind(keyboard),
        },
    )
    .unwrap();
    assert_eq!(
        apply(
            &mut project,
            Edit::SetController {
                id,
                field: ControllerField::Kind(ControllerKind::Formula(FormulaSettings::default())),
            }
        ),
        Err(EditError::InvalidController)
    );
}

fn send(to: u16, level: f32) -> MixerSend {
    MixerSend::audio(MixerTrackIndex(to), level)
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

#[test]
fn markers_stay_sorted_and_empty_loop_regions_are_rejected() {
    let f = fixture();
    let mut project = f.project.clone();
    let (early, edit) = new_marker(&mut project, Tick(0), None);
    apply(&mut project, edit).unwrap();
    let names: Vec<_> = project
        .playlist
        .markers
        .iter()
        .map(|marker| (marker.id, marker.name.as_str()))
        .collect();
    assert_eq!(names, [(early, "Marker 2"), (MarkerId(5001), "Verse")]);
    let region = Some(LoopRegion {
        start: Tick(96),
        end: Tick(96),
    });
    let before = project.clone();
    assert_eq!(
        apply(&mut project, Edit::SetLoopRegion { region }),
        Err(EditError::EmptyLoopRegion)
    );
    assert_eq!(project, before);
    assert_eq!(LoopRegion::between(Tick(5), Tick(5)), None);
}

#[test]
fn make_unique_copies_each_shared_source_once() {
    let f = fixture();
    let mut project = f.project.clone();
    let mut twin = f.clips[0];
    twin.id = ClipId(2010);
    twin.start = Tick(1536);
    apply(&mut project, Edit::AddClips { clips: vec![twin] }).unwrap();
    let ids = [f.clips[0].id, twin.id, f.clips[1].id];
    let edits = make_unique(&mut project, &ids).unwrap();
    apply(
        &mut project,
        Edit::Batch {
            label: EditLabel(Cow::Borrowed(labels::MAKE_UNIQUE)),
            edits,
        },
    )
    .unwrap();
    assert_eq!(project.patterns.len(), f.project.patterns.len() + 1);
    let copy = &project.patterns[1];
    assert_eq!(copy.name, "Pattern 1 #2");
    let original_notes = &f.project.patterns[0].lanes[0].notes;
    assert_eq!(copy.lanes[0].notes.len(), original_notes.len());
    assert!(
        copy.lanes[0]
            .notes
            .iter()
            .all(|note| original_notes.iter().all(|old| old.id != note.id))
    );
    let source_of = |id| project.clip(id).unwrap().source;
    assert_eq!(source_of(f.clips[0].id), source_of(twin.id));
    assert_eq!(
        source_of(twin.id),
        ClipSource::Pattern {
            pattern: copy.id,
            offset: Tick::ZERO,
        }
    );
    let audio = match source_of(f.clips[1].id) {
        ClipSource::Audio { channel, .. } => Some(channel),
        _ => None,
    };
    assert_ne!(audio, Some(f.audio_channel));
    assert_eq!(
        audio.and_then(|channel| project.channel_index(channel)),
        Some(2)
    );
    assert_eq!(
        make_unique(&mut project, &[ClipId(1)]),
        Err(EditError::ClipNotFound(ClipId(1)))
    );
}

#[test]
fn unique_names_skip_taken_numbers() {
    assert_eq!(unique_name("Kick", ["Kick"]), "Kick #2");
    assert_eq!(unique_name("Kick #2", ["Kick", "Kick #2"]), "Kick #3");
    assert_eq!(unique_name("Mix #b", ["Mix #b"]), "Mix #b #2");
}

#[test]
fn inserted_tracks_take_the_row_number() {
    let mut project = Project::new_default();
    let (_, edit) = insert_playlist_track(&mut project, 2, None).unwrap();
    apply(&mut project, edit).unwrap();
    assert_eq!(project.playlist.tracks[2].name, "Track 3");
    let rows = project.playlist.tracks.len();
    assert_eq!(
        insert_playlist_track(&mut project, rows + 1, None),
        Err(EditError::IndexOutOfRange(rows + 1))
    );
}

#[test]
fn cloned_tracks_copy_settings_and_clips_below_the_source() {
    let mut project = Project::new_default();
    let source = project.playlist.tracks[0].id;
    let pattern = project.patterns[0].id;
    let clip = Clip {
        id: project.allocate_clip_id(),
        track: source,
        start: Tick(96),
        length: Tick(384),
        source: ClipSource::Pattern {
            pattern,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    apply(&mut project, Edit::AddClips { clips: vec![clip] }).unwrap();
    apply(
        &mut project,
        Edit::SetPlaylistTrack {
            id: source,
            field: PlaylistTrackField::Mode(TrackMode::Audio),
        },
    )
    .unwrap();
    let (copy, edits) = clone_playlist_track(&mut project, source).unwrap();
    let inverse = apply(
        &mut project,
        Edit::Batch {
            label: EditLabel(Cow::Borrowed("clone")),
            edits,
        },
    )
    .unwrap();
    let tracks = &project.playlist.tracks;
    assert_eq!(tracks[1].id, copy);
    assert_eq!(
        (&tracks[1].name, tracks[1].mode),
        (&tracks[0].name, TrackMode::Audio)
    );
    let copied: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|c| c.track == copy)
        .collect();
    assert_eq!(copied.len(), 1);
    assert_eq!(
        (copied[0].start, copied[0].source),
        (clip.start, clip.source)
    );
    assert_ne!(copied[0].id, clip.id);
    apply(&mut project, inverse).unwrap();
    assert!(project.track(copy).is_none());
    assert_eq!(
        clone_playlist_track(&mut project, PlaylistTrackId(u32::MAX)).map(|(id, _)| id),
        Err(EditError::TrackNotFound(PlaylistTrackId(u32::MAX)))
    );
}

#[test]
fn removing_a_source_or_track_clears_its_launch_slots() {
    let f = fixture();
    let scenes = |project: &Project| -> Vec<u8> {
        project.performance.slots.iter().map(|s| s.scene).collect()
    };
    for (edit, left) in [
        (Edit::RemovePattern { id: f.pattern }, vec![1]),
        (
            Edit::RemoveChannel {
                id: f.audio_channel,
            },
            vec![0],
        ),
        (Edit::RemovePlaylistTrack { id: f.track }, vec![]),
    ] {
        let mut project = f.project.clone();
        apply(&mut project, edit).unwrap();
        assert_eq!(scenes(&project), left);
    }
}

#[test]
fn launch_slots_outside_the_grid_or_without_a_source_are_rejected() {
    let f = fixture();
    let slot = |scene, source| fixture::launch_slot(f.track, scene, source);
    let missing = ClipSource::Pattern {
        pattern: PatternId(9999),
        offset: Tick::ZERO,
    };
    for bad in [
        slot(crate::config::MAX_LAUNCH_SCENES, f.clips[0].source),
        slot(2, missing),
    ] {
        let mut project = f.project.clone();
        let edit = Edit::SetLaunchSlot {
            track: f.track,
            scene: bad.scene,
            slot: Some(bad),
        };
        assert_eq!(apply(&mut project, edit), Err(EditError::InvalidLaunchSlot));
        assert_eq!(project, f.project);
    }
}

#[test]
fn soloing_a_playlist_track_mutes_the_unlocked_others_and_toggles_back() {
    let mut project = Project::new_default();
    let ids: Vec<_> = project
        .playlist
        .tracks
        .iter()
        .take(3)
        .map(|t| t.id)
        .collect();
    project.playlist.tracks.truncate(3);
    project.playlist.tracks[2].mute_locked = true;
    let mutes = |project: &Project| -> Vec<bool> {
        project.playlist.tracks.iter().map(|t| t.muted).collect()
    };
    let run = |project: &mut Project| {
        let edits = solo_playlist_track(project, ids[0]).unwrap();
        for edit in edits {
            apply(project, edit).unwrap();
        }
    };
    run(&mut project);
    assert_eq!(
        mutes(&project),
        vec![false, true, false],
        "the locked track is left alone"
    );
    run(&mut project);
    assert_eq!(mutes(&project), vec![false, false, false]);
    assert_eq!(
        solo_playlist_track(&project, PlaylistTrackId(u32::MAX)),
        Err(EditError::TrackNotFound(PlaylistTrackId(u32::MAX)))
    );
}

#[test]
fn track_groups_span_the_grouped_rows_below_their_parent() {
    let mut project = Project::new_default();
    project.playlist.tracks.truncate(5);
    project.playlist.tracks[2].grouped = true;
    project.playlist.tracks[3].grouped = true;
    assert_eq!(playlist_track_group(&project, 0), 0..1);
    assert_eq!(playlist_track_group(&project, 1), 1..4);
    assert_eq!(playlist_track_group(&project, 3), 1..4);
    assert_eq!(playlist_track_group(&project, 4), 4..5);
    let group: Vec<_> = project.playlist.tracks[1..4].iter().map(|t| t.id).collect();
    for edit in solo_playlist_tracks(&project, &group).unwrap() {
        apply(&mut project, edit).unwrap();
    }
    let mutes: Vec<bool> = project.playlist.tracks.iter().map(|t| t.muted).collect();
    assert_eq!(mutes, vec![true, false, false, false, true]);
}

#[test]
fn auto_name_takes_the_first_clips_name_and_color() {
    let mut project = Project::new_default();
    let track = project.playlist.tracks[0].id;
    assert_eq!(auto_name_playlist_track(&project, track), Ok(Vec::new()));
    let pattern = project.patterns[0].clone();
    let clip = |id: u64, start: u64| Clip {
        id: ClipId(id),
        track,
        start: Tick(start),
        length: Tick(96),
        source: ClipSource::Pattern {
            pattern: pattern.id,
            offset: Tick::ZERO,
        },
        muted: false,
    };
    project.playlist.clips = vec![clip(9, 384), clip(8, 0)];
    for edit in auto_name_playlist_track(&project, track).unwrap() {
        apply(&mut project, edit).unwrap();
    }
    let named = &project.playlist.tracks[0];
    assert_eq!((&named.name, named.color), (&pattern.name, pattern.color));
    assert_eq!(auto_name_playlist_track(&project, track), Ok(Vec::new()));
}

#[test]
fn transposing_a_pattern_moves_every_note_inside_the_key_range() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[0].id;
    let notes = vec![
        note(1, 0),
        Note {
            key: 125,
            ..note(2, 96)
        },
    ];
    apply(
        &mut project,
        Edit::AddNotes {
            pattern,
            channel,
            notes,
        },
    )
    .unwrap();
    for edit in transpose_pattern(&project, pattern, 5).unwrap() {
        apply(&mut project, edit).unwrap();
    }
    let keys: Vec<u8> = project.patterns[0]
        .lane(channel)
        .map(|lane| lane.notes.iter().map(|n| n.key).collect())
        .unwrap_or_default();
    assert_eq!(keys, vec![65, 127]);
    assert_eq!(transpose_pattern(&project, pattern, 0), Ok(Vec::new()));
    assert!(transpose_pattern(&project, PatternId(u32::MAX), 1).is_err());
}

#[test]
fn a_new_pattern_needs_the_channels_of_its_lanes() {
    let f = fixture();
    let mut project = f.project.clone();
    let mut pattern = project.pattern(f.pattern).unwrap().clone();
    pattern.id = PatternId(9001);
    pattern.lanes.push(PatternLane {
        channel: ChannelId(9002),
        notes: vec![note(9003, 0)],
    });
    let before = project.clone();
    assert_eq!(
        apply(&mut project, Edit::AddPattern { pattern, index: 0 }),
        Err(EditError::ChannelNotFound(ChannelId(9002)))
    );
    assert_eq!(project, before);
}

#[test]
fn the_sandbox_choice_survives_a_state_change_but_not_another_plugin() {
    use studio_plugin::{ProcessorConfig, ProcessorId};

    let mut project = Project::new_default();
    let slot = project.allocate_effect_slot_id();
    let config = |id: &str| ProcessorConfig::new(ProcessorId::new(id));
    let target = ProcessorKey::Effect(slot);
    project.mixer.tracks[1]
        .effects
        .push(EffectSlot::new(slot, config("clap:a")));
    let undo = apply(
        &mut project,
        Edit::SetProcessorSandbox {
            target,
            sandbox: Some(true),
        },
    )
    .unwrap();
    let sandbox = |project: &Project| project.processor(target).unwrap().sandbox;
    assert_eq!(sandbox(&project), Some(true));
    let set = |id| Edit::SetProcessor {
        target,
        config: config(id),
    };
    apply(&mut project, set("clap:a")).unwrap();
    assert_eq!(sandbox(&project), Some(true));
    apply(&mut project, undo).unwrap();
    assert_eq!(sandbox(&project), None);
    apply(
        &mut project,
        Edit::SetProcessorSandbox {
            target,
            sandbox: Some(true),
        },
    )
    .unwrap();
    apply(&mut project, set("clap:b")).unwrap();
    assert_eq!(sandbox(&project), None);
}
