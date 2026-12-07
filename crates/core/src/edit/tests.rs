use std::borrow::Cow;
use std::path::PathBuf;

use super::*;
use crate::color::Rgb;
use crate::config::{MAX_CHANNELS, labels};
use crate::error::EditError;
use crate::ids::*;
use crate::project::*;
use crate::time::{Bpm, Tick, TimeSignature};

struct Fixture {
    project: Project,
    pattern: PatternId,
    channel: ChannelId,
    audio_channel: ChannelId,
    track: PlaylistTrackId,
    notes: [Note; 2],
    clips: [Clip; 2],
    sample: SampleRef,
}

fn note(id: u64, start: u64) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(start),
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
    }
}

fn clip(id: u64, track: PlaylistTrackId, start: u64, source: ClipSource) -> Clip {
    Clip {
        id: ClipId(id),
        track,
        start: Tick(start),
        length: Tick(384),
        source,
        muted: false,
    }
}

/// A default project with notes, pattern and audio clips, and a sample.
fn fixture() -> Fixture {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[0].id;
    let audio_channel = project.channels[1].id;
    let track = project.playlist.tracks[0].id;
    let notes = [note(1001, 0), note(1002, 96)];
    let pattern_source = ClipSource::Pattern {
        pattern,
        offset: Tick::ZERO,
    };
    let audio_source = ClipSource::Audio {
        channel: audio_channel,
        offset_frames: 0,
    };
    let clips = [
        clip(2001, track, 0, pattern_source),
        clip(2002, track, 768, audio_source),
    ];
    let sample = SampleRef {
        id: SampleId(3001),
        path: PathBuf::from("/samples/kick.wav"),
        relative_path: None,
    };
    for edit in [
        Edit::AddNotes {
            pattern,
            channel,
            notes: notes.to_vec(),
        },
        Edit::AddClips {
            clips: clips.to_vec(),
        },
        Edit::AddSample {
            sample: sample.clone(),
        },
    ] {
        apply(&mut project, edit).unwrap();
    }
    Fixture {
        project,
        pattern,
        channel,
        audio_channel,
        track,
        notes,
        clips,
        sample,
    }
}

/// One of every variant, including each field enum case.
fn every_edit(f: &Fixture) -> Vec<Edit> {
    let (pattern, channel, track) = (f.pattern, f.channel, f.track);
    let mut moved_note = f.notes[0];
    moved_note.start = Tick(480);
    let mut moved_clip = f.clips[0];
    moved_clip.start = Tick(3072);
    let mut edits = vec![
        Edit::AddChannel {
            channel: Channel::sampler(ChannelId(900), "New"),
            index: 1,
        },
        Edit::RemoveChannel { id: channel },
        Edit::RemoveChannel {
            id: f.audio_channel,
        },
        Edit::RemoveChannel {
            id: f.project.channels[3].id,
        },
        Edit::MoveChannel { id: channel, to: 3 },
        Edit::AddPattern {
            pattern: Pattern::numbered(PatternId(901), 2),
            index: 0,
        },
        Edit::RemovePattern { id: pattern },
        Edit::AddNotes {
            pattern,
            channel,
            notes: vec![note(1003, 48)],
        },
        Edit::AddNotes {
            pattern,
            channel: f.audio_channel,
            notes: vec![note(1004, 0)],
        },
        Edit::RemoveNotes {
            pattern,
            channel,
            ids: vec![f.notes[0].id],
        },
        Edit::RemoveNotes {
            pattern,
            channel,
            ids: f.notes.iter().map(|n| n.id).collect(),
        },
        Edit::ReplaceNotes {
            pattern,
            channel,
            notes: vec![moved_note],
        },
        Edit::AddPlaylistTrack {
            track: PlaylistTrack::numbered(PlaylistTrackId(902), 17),
            index: 2,
        },
        Edit::RemovePlaylistTrack { id: track },
        Edit::AddClips {
            clips: vec![clip(2003, track, 384, f.clips[0].source)],
        },
        Edit::RemoveClips {
            ids: vec![f.clips[0].id],
        },
        Edit::ReplaceClips {
            clips: vec![moved_clip],
        },
        Edit::SetTempo { tempo: Bpm(174.0) },
        Edit::SetTimeSignature {
            signature: TimeSignature {
                numerator: 3,
                denominator: 4,
            },
        },
        Edit::AddSample {
            sample: SampleRef {
                id: SampleId(1),
                ..f.sample.clone()
            },
        },
        Edit::RemoveSample { id: f.sample.id },
        Edit::SetPanelLayout {
            layout: PanelLayout::default(),
        },
    ];
    edits.extend(field_edits(f));
    edits.push(Edit::Batch {
        label: EditLabel(Cow::Borrowed("Group")),
        edits: vec![
            Edit::RemoveChannel { id: channel },
            Edit::RemovePattern { id: pattern },
            Edit::SetTempo { tempo: Bpm(90.0) },
        ],
    });
    edits
}

fn field_edits(f: &Fixture) -> Vec<Edit> {
    let color = Rgb(0x123456);
    let name = || "Renamed".to_owned();
    let channel_fields = [
        ChannelField::Name(name()),
        ChannelField::Color(color),
        ChannelField::Volume(0.5),
        ChannelField::Pan(-0.5),
        ChannelField::Muted(true),
        ChannelField::MixerTrack(MixerTrackIndex(4)),
        ChannelField::Kind(ChannelKind::AudioClip {
            sample: f.sample.id,
        }),
    ];
    let pattern_fields = [
        PatternField::Name(name()),
        PatternField::Color(color),
        PatternField::Length(PatternLength::Steps(32)),
    ];
    let track_fields = [
        PlaylistTrackField::Name(name()),
        PlaylistTrackField::Color(color),
        PlaylistTrackField::Muted(true),
        PlaylistTrackField::Height(TrackHeight::Large),
    ];
    let mixer_fields = [
        MixerTrackField::Name(name()),
        MixerTrackField::Color(color),
        MixerTrackField::Volume(0.2),
        MixerTrackField::Pan(1.0),
        MixerTrackField::Muted(true),
        MixerTrackField::Solo(true),
        MixerTrackField::RouteTo(MixerTrackIndex(2)),
    ];
    let channels = channel_fields.map(|field| Edit::SetChannel {
        id: f.channel,
        field,
    });
    let patterns = pattern_fields.map(|field| Edit::SetPattern {
        id: f.pattern,
        field,
    });
    let tracks = track_fields.map(|field| Edit::SetPlaylistTrack { id: f.track, field });
    let mixer = mixer_fields.map(|field| Edit::SetMixerTrack {
        index: MixerTrackIndex(1),
        field,
    });
    channels
        .into_iter()
        .chain(patterns)
        .chain(tracks)
        .chain(mixer)
        .collect()
}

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
