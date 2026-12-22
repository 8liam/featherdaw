//! Shared project fixture and the list of edits under test.

use std::borrow::Cow;
use std::path::PathBuf;

use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

use super::super::*;
use crate::color::Rgb;
use crate::controller::Controller;
use crate::ids::*;
use crate::project::*;
use crate::time::{Bpm, Tick, TimeSignature};

pub(super) struct Fixture {
    pub(super) project: Project,
    pub(super) pattern: PatternId,
    pub(super) channel: ChannelId,
    pub(super) audio_channel: ChannelId,
    pub(super) track: PlaylistTrackId,
    pub(super) notes: [Note; 2],
    pub(super) clips: [Clip; 2],
    pub(super) sample: SampleRef,
    pub(super) instrument: ChannelId,
    pub(super) effects: [EffectSlotId; 2],
    pub(super) controller: ControllerId,
}

fn processor(id: &str) -> ProcessorConfig {
    let mut config = ProcessorConfig::new(ProcessorId::new(id));
    config.state.set_param(ParamId(1), Some(0.25));
    config
}

pub(super) fn note(id: u64, start: u64) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(start),
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
        expr: Default::default(),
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
pub(super) fn fixture() -> Fixture {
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
        audio: Default::default(),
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
        Edit::AddChannel {
            channel: Channel::instrument(ChannelId(4001), "Synth", processor("test.synth")),
            index: 4,
        },
        Edit::AddEffect {
            track: MixerTrackIndex(1),
            slot: EffectSlot::new(EffectSlotId(4002), processor("test.delay")),
            index: 0,
        },
        Edit::AddEffect {
            track: MixerTrackIndex(1),
            slot: EffectSlot::new(EffectSlotId(4003), processor("test.gain")),
            index: 1,
        },
        Edit::SetLaunchSlot {
            track,
            scene: 0,
            slot: Some(launch_slot(track, 0, pattern_source)),
        },
        Edit::SetLaunchSlot {
            track,
            scene: 1,
            slot: Some(launch_slot(track, 1, audio_source)),
        },
        Edit::AddMarker {
            marker: TimeMarker {
                id: MarkerId(5001),
                at: Tick(384),
                name: "Verse".to_owned(),
                action: crate::MarkerAction::Skip,
                signature: None,
            },
        },
        Edit::AddController {
            controller: Controller::peak(ControllerId(6001), "Peak", MixerTrackIndex(1)),
            index: 0,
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
        instrument: ChannelId(4001),
        effects: [EffectSlotId(4002), EffectSlotId(4003)],
        controller: ControllerId(6001),
    }
}

/// One of every variant, including each field enum case.
pub(super) fn launch_slot(track: PlaylistTrackId, scene: u8, source: ClipSource) -> LaunchSlot {
    LaunchSlot {
        track,
        scene,
        content: LaunchContent::Clip {
            source,
            length: None,
        },
        mode: LaunchMode::default(),
        key: None,
    }
}

pub(super) fn every_edit(f: &Fixture) -> Vec<Edit> {
    let (pattern, channel, track) = (f.pattern, f.channel, f.track);
    let mut moved_note = f.notes[0].clone();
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
        // The fixture holds one pattern, so add a second to move past it.
        Edit::Batch {
            label: EditLabel(Cow::Borrowed(crate::config::labels::MOVE_PATTERN)),
            edits: vec![
                Edit::AddPattern {
                    pattern: Pattern::numbered(PatternId(902), 2),
                    index: 1,
                },
                Edit::MovePattern {
                    id: PatternId(902),
                    to: 0,
                },
            ],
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
        Edit::SetLaunchSlot {
            track,
            scene: 2,
            slot: Some(launch_slot(track, 2, f.clips[0].source)),
        },
        Edit::SetLaunchSlot {
            track,
            scene: 0,
            slot: None,
        },
        Edit::SetPerformance {
            enabled: true,
            quantize: LaunchQuantize::FourBars,
        },
        Edit::AddMarker {
            marker: TimeMarker {
                id: MarkerId(904),
                at: Tick(96),
                name: "Intro".to_owned(),
                action: crate::MarkerAction::None,
                signature: Some(crate::TimeSignature {
                    numerator: 3,
                    denominator: 4,
                }),
            },
        },
        Edit::RemoveMarker { id: MarkerId(5001) },
        Edit::SetMarker {
            id: MarkerId(5001),
            field: MarkerField::Name("Chorus".to_owned()),
        },
        Edit::SetMarker {
            id: MarkerId(5001),
            field: MarkerField::At(Tick(1536)),
        },
        Edit::SetMarker {
            id: MarkerId(5001),
            field: MarkerField::Action(crate::MarkerAction::Pause),
        },
        Edit::SetMarker {
            id: MarkerId(5001),
            field: MarkerField::Signature(Some(crate::TimeSignature {
                numerator: 7,
                denominator: 8,
            })),
        },
        Edit::SetLoopRegion {
            region: LoopRegion::between(Tick(384), Tick(0)),
        },
        Edit::SetTempo { tempo: Bpm(174.0) },
        Edit::SetSwing { swing: 0.5 },
        Edit::SetMpe {
            mpe: crate::MpeSettings {
                mode: crate::MpeMode::Lower,
                members: 7,
                bend_range: 24,
            },
        },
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
        Edit::SetPitchEdit {
            clip: f.clips[0].id,
            edit: Some(PitchEdit {
                clip: f.clips[0].id,
                source: f.sample.id,
                played: f.sample.id,
                sheet: PitchSheet {
                    frames: 48_000,
                    settings: PitchSettings::default(),
                    notes: vec![PitchNote::unedited(0, 24_000, 60.0)],
                },
            }),
        },
        Edit::AddEffect {
            track: MixerTrackIndex(1),
            slot: EffectSlot::new(EffectSlotId(903), processor("test.delay")),
            index: 1,
        },
        Edit::AddController {
            controller: Controller::peak(ControllerId(904), "Peak 2", MixerTrackIndex(2)),
            index: 1,
        },
        Edit::RemoveController { id: f.controller },
        Edit::RemoveEffect { id: f.effects[0] },
        Edit::MoveEffect {
            id: f.effects[0],
            to: 1,
        },
        Edit::SetEffect {
            id: f.effects[1],
            field: EffectField::Enabled(false),
        },
        Edit::SetEffect {
            id: f.effects[1],
            field: EffectField::Mix(0.5),
        },
        Edit::SetEffect {
            id: f.effects[1],
            field: EffectField::Name(Some("Renamed".to_owned())),
        },
        Edit::SetProcessorParam {
            target: ProcessorKey::Channel(f.instrument),
            param: ParamId(1),
            value: Some(0.75),
        },
        Edit::SetProcessorParam {
            target: ProcessorKey::Effect(f.effects[0]),
            param: ParamId(1),
            value: None,
        },
        Edit::SetProcessorParam {
            target: ProcessorKey::Effect(f.effects[1]),
            param: ParamId(7),
            value: Some(3.0),
        },
        Edit::SetProcessor {
            target: ProcessorKey::Channel(f.instrument),
            config: processor("test.other"),
        },
        Edit::RemoveChannel { id: f.instrument },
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
        ChannelField::Icon(Some(crate::ChannelIcon::Drums)),
        ChannelField::MuteLocked(true),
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
        PlaylistTrackField::Mode(TrackMode::Audio),
        PlaylistTrackField::MuteLocked(true),
        PlaylistTrackField::Icon(Some(ChannelIcon::Drums)),
        PlaylistTrackField::Grouped(true),
    ];
    let mixer_fields = [
        MixerTrackField::Name(name()),
        MixerTrackField::Color(color),
        MixerTrackField::Volume(0.2),
        MixerTrackField::Pan(1.0),
        MixerTrackField::Muted(true),
        MixerTrackField::Solo(true),
        MixerTrackField::RouteTo(MixerTrackIndex(2)),
        MixerTrackField::PhaseInverted(true),
        MixerTrackField::SwapStereo(true),
        MixerTrackField::StereoSeparation(-0.5),
        MixerTrackField::EffectsBypassed(true),
        MixerTrackField::Armed(true),
        MixerTrackField::Input(Some(1)),
        MixerTrackField::Monitor(MonitorMode::Auto),
        MixerTrackField::RecordWet(true),
        MixerTrackField::Icon(Some(ChannelIcon::Voice)),
    ];
    let controller_fields = [
        ControllerField::Name(name()),
        ControllerField::Source(MixerTrackIndex(3)),
        ControllerField::Base(0.25),
        ControllerField::Volume(-0.5),
        ControllerField::Tension(0.3),
        ControllerField::AttackMs(20.0),
        ControllerField::ReleaseMs(400.0),
        ControllerField::Targets(vec![crate::controller::TargetLink::full(
            crate::automation::AutomationTarget::Tempo,
        )]),
        ControllerField::Lfo(crate::controller::Lfo {
            amount: 0.5,
            sync_beats: Some(1.0),
            ..crate::controller::Lfo::default()
        }),
        ControllerField::Kind(crate::controller::ControllerKind::Xy(
            crate::controller::XySettings { x: 0.2, y: 0.8 },
        )),
    ];
    let controllers = controller_fields.map(|field| Edit::SetController {
        id: f.controller,
        field,
    });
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
        .chain(controllers)
        .chain([
            Edit::SetMixerSends {
                index: MixerTrackIndex(1),
                sends: vec![MixerSend::audio(MixerTrackIndex(3), 0.5)],
            },
            Edit::SetMixerSends {
                index: MixerTrackIndex(1),
                sends: vec![MixerSend {
                    to: MixerTrackIndex(3),
                    level: 0.5,
                    sidechain: true,
                }],
            },
        ])
        .collect()
}
