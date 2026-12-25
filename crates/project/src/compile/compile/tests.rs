use std::sync::Arc;

use studio_core::{
    ChannelId, Clip, ClipId, Note, NoteId, Pattern, PatternId, PatternLane, PatternLength,
    SampleBuffer, SampleId,
};

use super::*;
use crate::PendingStretch;
use crate::config::STRETCH_CACHE_IDLE_ENTRIES;

fn note(id: u64, tick: u64, muted: bool) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(tick),
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: -0.3,
        muted,
        expr: Default::default(),
    }
}

#[test]
fn maps_sample_channel_and_pattern_ids_and_filters_muted_events() {
    let mut project = Project::new_default();
    let first = ChannelId(40);
    let second = ChannelId(30);
    project.channels[0].id = first;
    project.channels[0].mixer_track = MixerTrackIndex(4);
    project.channels[0].kind = ChannelKind::Sampler {
        sample: Some(SampleId(5)),
        root_key: 63,
    };
    project.channels[1].id = second;
    project.channels[1].kind = ChannelKind::AudioClip {
        sample: SampleId(6),
    };

    let pattern = PatternId(60);
    project.patterns.push(Pattern::numbered(pattern, 2));
    project.patterns[0].length = PatternLength::Steps(13);
    project.patterns[1].lanes = vec![
        PatternLane {
            channel: second,
            notes: vec![note(1, 200, false), note(2, 780, true)],
        },
        PatternLane {
            channel: first,
            notes: vec![note(3, 20, false)],
        },
    ];

    let track = project.playlist.tracks[0].id;
    let muted_track = project.playlist.tracks[1].id;
    project.playlist.tracks[1].muted = true;
    let from_pattern = ClipSource::Pattern {
        pattern,
        offset: Tick(9),
    };
    let from_audio = ClipSource::Audio {
        channel: second,
        offset_frames: 8,
        audio: Default::default(),
    };
    project.playlist.clips = vec![
        Clip {
            id: ClipId(1),
            track,
            start: Tick(300),
            length: Tick(30),
            source: from_audio,
            muted: false,
        },
        Clip {
            id: ClipId(2),
            track,
            start: Tick(10),
            length: Tick(500),
            source: from_pattern,
            muted: false,
        },
        Clip {
            id: ClipId(3),
            track,
            start: Tick(1000),
            length: Tick(30),
            source: from_audio,
            muted: true,
        },
        Clip {
            id: ClipId(4),
            track: muted_track,
            start: Tick(2000),
            length: Tick(30),
            source: from_audio,
            muted: false,
        },
    ];
    let buffer = Arc::new(SampleBuffer {
        sample_rate: 48000,
        channels: 1,
        frames: 1,
        data: Box::new([0.5]),
    });
    let mut pool = SamplePool::new();
    pool.insert(SampleId(5), buffer.clone());

    let song = compile_song(&project, &pool, &ProcessorSlots::default());
    assert_eq!(song.channels[0].sample.as_ref(), Some(&buffer));
    assert_eq!(song.channels[0].root_key, 63);
    assert_eq!(song.channels[0].mixer_track, 4);
    assert!(song.channels[1].sample.is_none());
    assert_eq!(song.patterns[0].length, Tick(312));
    assert_eq!(song.patterns[1].length, Tick(1152));
    let notes: Vec<_> = song.patterns[1]
        .notes
        .iter()
        .map(|note| (note.start, note.channel))
        .collect();
    assert_eq!(notes, vec![(Tick(20), 0), (Tick(200), 1)]);
    assert_eq!(song.clips.len(), 2);
    assert_eq!(
        song.clips[0].kind,
        RenderClipKind::Pattern {
            pattern: 1,
            offset: Tick(9)
        }
    );
    assert_eq!(
        song.clips[1].kind,
        RenderClipKind::Audio {
            channel: 1,
            offset_frames: 8,
            audio: Default::default(),
        }
    );
    assert_eq!(song.song_length, Tick(510));
    assert!(song.clip_buffers.is_empty());
}

#[test]
fn the_time_selection_reaches_the_song() {
    let mut project = Project::new_default();
    let compile = |project: &Project| {
        compile_song(project, &SamplePool::default(), &ProcessorSlots::default())
    };
    assert_eq!(compile(&project).loop_region, None);
    project.playlist.loop_region = studio_core::LoopRegion::between(Tick(96), Tick(384));
    assert_eq!(compile(&project).loop_region, project.playlist.loop_region);
}

#[test]
fn skip_markers_jump_to_the_next_marker_and_pause_markers_stop() {
    use studio_core::{MarkerAction, MarkerId, RenderMarker, RenderMarkerAction, TimeMarker};
    let mut project = Project::new_default();
    let marker = |id, at, action| TimeMarker {
        id: MarkerId(id),
        at: Tick(at),
        name: String::new(),
        action,
        signature: None,
    };
    project.playlist.markers = vec![
        marker(1, 96, MarkerAction::Skip),
        marker(2, 192, MarkerAction::None),
        marker(3, 384, MarkerAction::Pause),
        marker(4, 768, MarkerAction::Skip),
    ];
    let song = compile_song(&project, &SamplePool::default(), &ProcessorSlots::default());
    assert_eq!(
        song.markers,
        vec![
            RenderMarker {
                at: Tick(96),
                action: RenderMarkerAction::Skip { to: Tick(192) },
            },
            RenderMarker {
                at: Tick(384),
                action: RenderMarkerAction::Pause,
            },
        ],
        "a skip with no marker after it does nothing"
    );
}

#[test]
fn stretched_clips_share_prepared_audio_and_overlaps_crossfade() {
    use studio_core::{AudioClipParams, ClipStretch, FadeCurve, RenderClipAudio};

    let mut project = Project::new_default();
    let channel = project.channels[1].id;
    project.channels[1].kind = ChannelKind::AudioClip {
        sample: SampleId(6),
    };
    let track = project.playlist.tracks[0].id;
    let stretched = AudioClipParams {
        stretch: ClipStretch::Ratio { ppm: 1_500_000 },
        pitch_cents: 1200,
        ..AudioClipParams::default()
    };
    let audio_clip = |id: u64, start: u64, audio: AudioClipParams| Clip {
        id: ClipId(id),
        track,
        start: Tick(start),
        length: Tick(100),
        source: ClipSource::Audio {
            channel,
            offset_frames: 0,
            audio,
        },
        muted: false,
    };
    project.playlist.clips = vec![
        audio_clip(1, 0, stretched),
        audio_clip(2, 60, stretched),
        audio_clip(3, 500, AudioClipParams::default()),
    ];
    let frames = 4800;
    let mut pool = SamplePool::new();
    pool.insert(
        SampleId(6),
        Arc::new(SampleBuffer {
            sample_rate: 48000,
            channels: 1,
            frames,
            data: vec![0.25; frames].into_boxed_slice(),
        }),
    );
    let song = compile_song(&project, &pool, &ProcessorSlots::default());
    assert_eq!(
        song.clip_buffers.len(),
        1,
        "one buffer per sample and ratio"
    );
    assert_eq!(song.clip_buffers[0].frames, frames * 3);
    let audio: Vec<RenderClipAudio> = song
        .clips
        .iter()
        .filter_map(|clip| match clip.kind {
            RenderClipKind::Audio { audio, .. } => Some(audio),
            RenderClipKind::Pattern { .. } => None,
        })
        .collect();
    assert_eq!(audio.len(), 3);
    assert_eq!(audio[0].buffer, Some(0));
    assert_eq!(audio[0].buffer_ppm, 3_000_000);
    assert_eq!(audio[0].speed_ppm, 2_000_000);
    assert_eq!(audio[0].fades.fade_out, Tick(40));
    assert_eq!(audio[0].fades.fade_out_curve, FadeCurve::EqualPower);
    assert_eq!(audio[1].fades.fade_in, Tick(40));
    assert_eq!(audio[2], RenderClipAudio::default());
    // A second compile reuses the stretched audio.
    let again = compile_song(&project, &pool, &ProcessorSlots::default());
    assert!(Arc::ptr_eq(&song.clip_buffers[0], &again.clip_buffers[0]));
}

#[test]
fn preserves_track_number_and_repairs_bad_routes() {
    let mut project = Project::new_default();
    for (index, track) in project.mixer.tracks.iter_mut().enumerate() {
        track.pan = index as f32 / 100.0;
    }
    project.mixer.tracks[1].route_to = MixerTrackIndex(4);
    project.mixer.tracks[3].route_to = MixerTrackIndex(2);
    project.mixer.tracks[2].route_to = MixerTrackIndex(3);
    project.mixer.tracks[5].route_to = MixerTrackIndex(5);
    project.mixer.tracks[6].route_to = MixerTrackIndex(u16::MAX);
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    for (model, render) in project.mixer.tracks.iter().zip(&song.mixer) {
        assert_eq!(model.pan, render.pan);
    }
    let routes: Vec<_> = song
        .mixer
        .iter()
        .take(7)
        .map(|track| track.route_to)
        .collect();
    assert_eq!(routes, vec![0, 4, 3, 0, 0, 0, 0]);
}

#[test]
fn sends_are_compiled_and_dropped_when_the_routing_is_invalid() {
    use studio_core::MixerSend;

    let mut project = Project::new_default();
    project.mixer.tracks[1].sends = vec![
        MixerSend::audio(MixerTrackIndex(2), 0.5),
        MixerSend::audio(MixerTrackIndex(3), 0.25),
    ];
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    let sends: Vec<_> = song.mixer[1].sends.iter().flatten().copied().collect();
    assert_eq!(
        sends,
        [
            RenderSend {
                to: 2,
                level: 0.5,
                sidechain: false
            },
            RenderSend {
                to: 3,
                level: 0.25,
                sidechain: false
            }
        ]
    );

    project.mixer.tracks[2].sends = vec![MixerSend::audio(MixerTrackIndex(1), 1.0)];
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert!(song.mixer.iter().all(|track| track.sends[0].is_none()));
}

#[test]
fn instruments_and_effects_get_their_slots() {
    use studio_core::{Channel, EffectSlot, ProcessorKey};
    use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};

    let mut project = Project::new_default();
    let synth = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    let delay = ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID));
    let id = project.allocate_channel_id();
    project
        .channels
        .push(Channel::instrument(id, "Synth", synth));
    let effects: Vec<_> = (0..3)
        .map(|_| EffectSlot::new(project.allocate_effect_slot_id(), delay.clone()))
        .collect();
    project.mixer.tracks[2].effects = effects.clone();
    project.mixer.tracks[2].effects[1].enabled = false;
    project.mixer.tracks[2].effects[2].mix = 0.25;

    let mut host = crate::ProcessorHost::new(
        std::sync::Arc::new(Registry::with_builtins()),
        ProcessSetup {
            sample_rate: 48_000,
            max_block_frames: 512,
        },
    );
    host.sync(&project);
    let song = compile_song(&project, &SamplePool::new(), host.slots());
    let channel = song.channels.last().unwrap();
    assert_eq!(
        channel.instrument,
        host.slots().get(ProcessorKey::Channel(id))
    );
    assert!(channel.instrument.is_some() && channel.sample.is_none());
    assert!(song.channels[0].instrument.is_none());
    let chain = song.mixer[2].effects;
    let slot = |index: usize| host.slots().get(ProcessorKey::Effect(effects[index].id));
    assert_eq!(
        chain[0].map(|effect| (effect.slot, effect.enabled)),
        slot(0).map(|slot| (slot, true))
    );
    // A disabled slot keeps its place, so switching it fades.
    assert_eq!(
        chain[1].map(|effect| (effect.slot, effect.enabled)),
        slot(1).map(|slot| (slot, false))
    );
    assert_eq!(
        chain[2].map(|effect| (effect.slot, effect.mix)),
        slot(2).map(|slot| (slot, 0.25))
    );
    assert!(chain[3..].iter().all(Option::is_none));

    // The FX master switch empties the chain but leaves each slot enabled.
    project.mixer.tracks[2].effects_bypassed = true;
    let song = compile_song(&project, &SamplePool::new(), host.slots());
    assert!(song.mixer[2].effects.iter().all(Option::is_none));
    assert!(project.mixer.tracks[2].effects[0].enabled);
}

#[test]
fn stereo_tools_reach_the_render_track() {
    let mut project = Project::new_default();
    let track = &mut project.mixer.tracks[3];
    track.phase_inverted = true;
    track.swap_stereo = true;
    track.stereo_separation = -0.5;
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(
        song.mixer[3].stereo,
        studio_core::RenderStereo {
            phase_inverted: true,
            swap: true,
            separation: -0.5,
        }
    );
    assert_eq!(song.mixer[1].stereo, studio_core::RenderStereo::NEUTRAL);
}

fn automation_clip(
    project: &mut Project,
    automation: studio_core::AutomationId,
    start: u64,
    length: u64,
) -> Clip {
    Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[0].id,
        start: Tick(start),
        length: Tick(length),
        source: ClipSource::Automation {
            automation,
            offset: Tick::ZERO,
        },
        muted: false,
    }
}

#[test]
fn synth_cutoff_automation_becomes_a_lane_on_its_slot() {
    use studio_core::{
        Automation, AutomationPoint, AutomationTarget, Channel, CurveShape, RenderAutomationTarget,
    };
    use studio_plugin::{ParamId, ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};

    const CUTOFF: ParamId = ParamId(5);
    let mut project = Project::new_default();
    let synth = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    let channel = project.allocate_channel_id();
    project
        .channels
        .push(Channel::instrument(channel, "Synth", synth));
    let id = project.allocate_automation_id();
    let target = AutomationTarget::Processor {
        owner: ProcessorKey::Channel(channel),
        param: CUTOFF,
    };
    let mut automation = Automation::flat(id, "Cutoff", target, 0.0, Tick(96));
    automation.points[1].value = 1.0;
    automation.points.push(AutomationPoint {
        time: Tick(192),
        value: 0.0,
        shape: CurveShape::Hold,
        tension: 0.0,
    });
    project.automation.push(automation);
    let clip = automation_clip(&mut project, id, 96, 192);
    project.playlist.clips.push(clip);

    let mut host = crate::ProcessorHost::new(
        Arc::new(Registry::with_builtins()),
        ProcessSetup {
            sample_rate: 48_000,
            max_block_frames: 512,
        },
    );
    host.sync(&project);
    let song = compile_song(&project, &SamplePool::new(), host.slots());
    assert_eq!(song.song_length, Tick(288));
    assert_eq!(song.automation.len(), 1, "one lane expected");
    let lane = &song.automation[0];
    let slot = host.slots().get(ProcessorKey::Channel(channel)).unwrap();
    assert_eq!(
        lane.target,
        RenderAutomationTarget::Processor {
            slot,
            param: CUTOFF
        }
    );
    // The synth's cutoff knob is logarithmic from 20 Hz to 20 kHz.
    let at = |tick: f64| lane.value_at(tick).unwrap();
    assert_eq!(lane.value_at(95.0), None);
    assert!((at(96.0) - 20.0).abs() < 1e-6);
    assert!((at(144.0) - 632.455).abs() < 0.01);
    assert!((at(192.0) - 20_000.0).abs() < 1e-6);
    // Back down to the bottom at the clip's end, which then holds.
    assert!((at(240.0) - 632.455).abs() < 0.01);
    assert!((at(288.0) - 20.0).abs() < 1e-6);
    assert!((at(10_000.0) - 20.0).abs() < 1e-6);
}

#[test]
fn overlapping_clips_of_one_target_hand_over_and_others_are_skipped() {
    use studio_core::{Automation, AutomationTarget, MixerAutomation, RenderAutomationTarget};

    let mut project = Project::new_default();
    let volume = AutomationTarget::MixerTrack {
        track: MixerTrackIndex(1),
        param: MixerAutomation::Volume,
    };
    let low = project.allocate_automation_id();
    let high = project.allocate_automation_id();
    let gone = project.allocate_automation_id();
    project
        .automation
        .push(Automation::flat(low, "Low", volume, 0.25, Tick(96)));
    project
        .automation
        .push(Automation::flat(high, "High", volume, 0.75, Tick(96)));
    let missing = AutomationTarget::Channel {
        channel: ChannelId(999),
        param: studio_core::ChannelAutomation::Pan,
    };
    project
        .automation
        .push(Automation::flat(gone, "Gone", missing, 0.5, Tick(96)));
    for (id, start) in [(low, 0), (high, 48), (gone, 0)] {
        let clip = automation_clip(&mut project, id, start, 96);
        project.playlist.clips.push(clip);
    }
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(song.automation.len(), 1, "one lane expected");
    let lane = &song.automation[0];
    assert_eq!(lane.target, RenderAutomationTarget::MixerVolume(1));
    assert_eq!(lane.spans.len(), 2);
    assert_eq!(lane.spans[0].end, Tick(48));
    assert_eq!(lane.value_at(10.0), Some(0.5));
    assert_eq!(lane.value_at(60.0), Some(1.5));
    assert!(song.clips.is_empty());
}

#[test]
fn the_tempo_map_follows_audible_tempo_clips() {
    use studio_core::{Automation, AutomationPoint, AutomationTarget, CurveShape};

    let mut project = Project::new_default();
    project.tempo = studio_core::Bpm(120.0);
    assert!(!tempo_map(&project).is_automated());

    let id = project.allocate_automation_id();
    project.automation.push(Automation {
        id,
        name: "Tempo".into(),
        color: studio_core::DEFAULT_AUTOMATION_COLOR,
        target: AutomationTarget::Tempo,
        points: vec![AutomationPoint {
            time: Tick::ZERO,
            value: 1.0,
            shape: CurveShape::Hold,
            tension: 0.0,
        }],
        pattern: None,
    });
    let track = project.playlist.tracks[0].id;
    let clip = ClipId(project.allocate_id());
    project.playlist.clips.push(Clip {
        id: clip,
        track,
        start: Tick(384),
        length: Tick(384),
        source: ClipSource::Automation {
            automation: id,
            offset: Tick::ZERO,
        },
        muted: false,
    });
    let map = tempo_map(&project);
    assert!(map.is_automated());
    // Two seconds of 120 BPM, then a bar at the automation maximum.
    let bar = 4.0 * 60.0 / studio_core::TEMPO_AUTOMATION_MAX;
    assert!((map.seconds_at(768.0) - 2.0 - bar).abs() < 1e-6);
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(song.tempo_map, map);

    project.playlist.tracks[0].muted = true;
    assert!(!tempo_map(&project).is_automated());
}

#[test]
fn pattern_envelopes_play_under_every_loop_of_their_pattern() {
    use studio_core::{
        Automation, AutomationPoint, AutomationTarget, ChannelAutomation, CurveShape,
        RenderAutomationTarget,
    };

    let mut project = Project::new_default();
    project.playlist.clips.clear();
    let channel = project.channels[0].id;
    let pattern = project.patterns[0].id;
    // One bar of 4/4 is 384 ticks.
    project.patterns[0].length = PatternLength::Steps(16);
    let id = project.allocate_automation_id();
    let point = |time, value| AutomationPoint {
        time: Tick(time),
        value,
        shape: CurveShape::Hold,
        tension: 0.0,
    };
    project.automation.push(Automation {
        id,
        name: "Pan".into(),
        color: studio_core::DEFAULT_AUTOMATION_COLOR,
        target: AutomationTarget::Channel {
            channel,
            param: ChannelAutomation::Pan,
        },
        points: vec![point(0, 0.0), point(192, 1.0)],
        pattern: Some(pattern),
    });
    let track = project.playlist.tracks[0].id;
    let clip = ClipId(project.allocate_id());
    project.playlist.clips.push(Clip {
        id: clip,
        track,
        start: Tick(768),
        length: Tick(768 + 96),
        source: ClipSource::Pattern {
            pattern,
            offset: Tick(96),
        },
        muted: false,
    });
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(song.automation.len(), 1, "one lane expected");
    let lane = &song.automation[0];
    assert_eq!(lane.target, RenderAutomationTarget::ChannelPan(0));
    let spans: Vec<_> = lane
        .spans
        .iter()
        .map(|span| (span.start.0, span.end.0, span.offset.0))
        .collect();
    // The clip starts a beat into the pattern and loops it twice more.
    assert_eq!(
        spans,
        vec![(768, 1056, 96), (1056, 1440, 0), (1440, 1632, 0)]
    );
    // Hard left on the first beat of each loop, hard right from beat three.
    assert_eq!(lane.value_at(1060.0), Some(-1.0));
    assert_eq!(lane.value_at(1250.0), Some(1.0));

    project.patterns.clear();
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert!(song.automation.is_empty());
}

#[test]
fn compiled_notes_carry_the_release_velocity() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let mut released = note(1, 0, false);
    released.expr.release = 0.2;
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![released],
    }];
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(song.patterns[0].notes[0].release, 0.2);
}

#[test]
fn swing_delays_odd_steps_inside_the_loop() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    project.swing = studio_core::SWING_MAX;
    project.patterns[0].length = PatternLength::Steps(2);
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![note(1, 0, false), note(2, 24, false)],
    }];
    let song = compile_song(&project, &SamplePool::default(), &ProcessorSlots::default());
    let starts = song.patterns[0]
        .notes
        .iter()
        .map(|note| note.start.0)
        .collect::<Vec<_>>();
    assert_eq!(starts, vec![0, 36]);

    project.swing = 0.0;
    let song = compile_song(&project, &SamplePool::default(), &ProcessorSlots::default());
    assert_eq!(song.patterns[0].notes[1].start, Tick(24));
}

#[test]
fn channel_swing_mix_scales_the_delay() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    project.swing = studio_core::SWING_MAX;
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![note(1, 24, false), note(2, 72, false)],
    }];
    let starts = |project: &Project| {
        compile_song(project, &SamplePool::default(), &ProcessorSlots::default()).patterns[0]
            .notes
            .iter()
            .map(|note| note.start.0)
            .collect::<Vec<_>>()
    };
    // Full swing on a full mix delays odd steps by half a step (12 ticks).
    assert_eq!(starts(&project), vec![36, 84]);
    project.channels[0].voice.swing_mix = 0.5;
    assert_eq!(starts(&project), vec![30, 78]);
    project.channels[0].voice.swing_mix = 0.0;
    assert_eq!(starts(&project), vec![24, 72]);
}

#[test]
fn sidechain_flags_and_peak_controllers_are_compiled() {
    use studio_core::{
        AutomationScale, AutomationTarget, ChannelAutomation, Controller, ControllerKind,
        FormulaSettings, MixerAutomation, MixerSend, RenderAutomationTarget, RenderControllerKind,
        TargetLink,
    };

    let mut project = Project::new_default();
    project.mixer.tracks[1].sends = vec![MixerSend {
        to: MixerTrackIndex(2),
        level: 0.5,
        sidechain: true,
    }];
    let id = project.allocate_controller_id();
    let mut controller = Controller::peak(id, "Peak", MixerTrackIndex(1));
    controller.targets = vec![
        TargetLink {
            min: 0.25,
            ..TargetLink::full(AutomationTarget::MixerTrack {
                track: MixerTrackIndex(3),
                param: MixerAutomation::Pan,
            })
        },
        // A channel that does not exist is skipped.
        TargetLink::full(AutomationTarget::Channel {
            channel: ChannelId(999),
            param: ChannelAutomation::Volume,
        }),
    ];
    project.controllers.push(controller);
    let formula = project.allocate_controller_id();
    project.controllers.push(Controller::new(
        formula,
        "Formula",
        ControllerKind::Formula(FormulaSettings::default()),
    ));
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    assert_eq!(
        song.mixer[1].sends[0],
        Some(RenderSend {
            to: 2,
            level: 0.5,
            sidechain: true
        })
    );
    let compiled = &song.controllers[0];
    assert!(matches!(
        compiled.kind,
        RenderControllerKind::Peak { source: 1, .. }
    ));
    assert_eq!(compiled.targets.len(), 1);
    assert_eq!(compiled.targets[0].min, 0.25);
    assert!(matches!(
        &song.controllers[1].kind,
        RenderControllerKind::Formula { ops, .. } if !ops.is_empty()
    ));
    assert_eq!(
        compiled.targets[0].target,
        RenderAutomationTarget::MixerPan(3)
    );
    assert_eq!(
        compiled.targets[0].scale,
        AutomationScale::Linear {
            min: -1.0,
            max: 1.0
        }
    );
}

#[test]
fn a_layer_plays_its_notes_on_each_child() {
    use studio_core::Channel;

    let mut project = Project::new_default();
    let kick = project.channels[0].id;
    let clap = project.channels[1].id;
    let gone = ChannelId(999);
    let layer = Channel::layer(ChannelId(500), "Layer", vec![clap, gone, kick]);
    let nested = Channel::layer(ChannelId(501), "Nested", vec![ChannelId(500), clap]);
    project.channels.push(layer);
    project.channels.push(nested);
    project.channels[0].voice.mono = true;
    project.patterns.push(Pattern {
        id: PatternId(77),
        name: "Layered".into(),
        color: studio_core::Rgb(0),
        length: PatternLength::Auto,
        lanes: vec![
            PatternLane {
                channel: ChannelId(500),
                notes: vec![note(1, 0, false)],
            },
            PatternLane {
                channel: ChannelId(501),
                notes: vec![note(2, 24, false)],
            },
        ],
    });
    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    let notes = &song.patterns.last().unwrap().notes;
    let played: Vec<_> = notes
        .iter()
        .map(|note| (note.start.0, note.channel))
        .collect();
    // Deleted children are skipped, and a layer inside a layer plays nothing.
    assert_eq!(played, [(0, 1), (0, 0), (24, 1)]);
    assert_eq!(song.channels[4].children, [1, 0]);
    assert!(song.channels[4].sample.is_none() && song.channels[4].instrument.is_none());
    assert!(song.channels[0].voice.mono);
    assert!(song.channels[0].children.is_empty());
}

/// A song of `count` chopped audio clips over the default tracks, each
/// overlapping the next on its track.
fn chopped_song(count: u64) -> Project {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    project.channels[0].kind = ChannelKind::AudioClip {
        sample: SampleId(1),
    };
    let tracks: Vec<_> = project
        .playlist
        .tracks
        .iter()
        .map(|track| track.id)
        .collect();
    let per_track = count / tracks.len() as u64;
    project.playlist.clips = (0..count)
        .map(|index| Clip {
            id: ClipId(index + 1),
            track: tracks[(index / per_track.max(1)) as usize % tracks.len()],
            start: Tick((index % per_track.max(1)) * 90),
            length: Tick(100),
            source: ClipSource::Audio {
                channel,
                offset_frames: 0,
                audio: Default::default(),
            },
            muted: index % 7 == 0,
        })
        .collect();
    project
        .playlist
        .clips
        .sort_by_key(|clip| (clip.start, clip.id));
    project
}

/// Timing harness: `cargo test -p studio-project --release compile_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn compile_timing() {
    const RUNS: u32 = 5;
    let pool = SamplePool::new();
    for count in [4_000, 16_000] {
        let project = chopped_song(count);
        let started = std::time::Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(compile_song(&project, &pool, &ProcessorSlots::default()));
        }
        println!(
            "compile_song {count} audio clips: {:.2} ms",
            started.elapsed().as_secs_f64() * 1000.0 / f64::from(RUNS)
        );
    }
}

#[test]
fn launch_slots_resolve_and_audio_loops_round_to_beats() {
    use studio_core::audio::{RenderLaunchContent, RenderPerformance};
    use studio_core::{LaunchContent, LaunchMode, LaunchSlot};
    let mut project = Project::new_default();
    project.tempo = Bpm(120.0);
    project.channels[0].kind = ChannelKind::AudioClip {
        sample: SampleId(5),
    };
    let tracks: Vec<_> = project.playlist.tracks.iter().map(|t| t.id).collect();
    project.playlist.tracks[1].muted = true;
    let slot = |track: usize, source| LaunchSlot {
        track: tracks[track],
        scene: 0,
        content: LaunchContent::Clip {
            source,
            length: None,
        },
        mode: LaunchMode::Trigger,
        key: None,
    };
    let audio = ClipSource::Audio {
        channel: project.channels[0].id,
        offset_frames: 0,
        audio: Default::default(),
    };
    let pattern = ClipSource::Pattern {
        pattern: project.patterns[0].id,
        offset: Tick::ZERO,
    };
    project.performance.slots = vec![slot(0, audio), slot(1, pattern)];
    let mut pool = SamplePool::new();
    // 1.04 seconds: a little over two beats.
    let frames = 49_920;
    pool.insert(
        SampleId(5),
        Arc::new(SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames,
            data: vec![0.0; frames].into(),
        }),
    );
    let compile =
        |project: &Project| compile_song(project, &pool, &ProcessorSlots::default()).performance;
    assert_eq!(compile(&project), RenderPerformance::default());
    project.performance.enabled = true;
    let compiled = compile(&project);
    let lengths: Vec<_> = compiled
        .slots
        .iter()
        .map(|slot| match slot.content {
            RenderLaunchContent::Clip { length, .. } => (slot.muted, length),
            RenderLaunchContent::Stop => (slot.muted, Tick::ZERO),
        })
        .collect();
    let bar = project.patterns[0].length_ticks(project.time_signature);
    assert_eq!(lengths, [(false, Tick(192)), (true, bar)]);
}

/// A project with one clip of `sample`, `seconds` of stereo audio at 48 kHz,
/// fitted to a source tempo of 100 BPM at the project's 120.
fn fitted_clip(sample: SampleId, seconds: usize) -> (Project, SamplePool) {
    use studio_core::{AudioClipParams, ClipStretch};

    let mut project = Project::new_default();
    let channel = project.channels[1].id;
    project.channels[1].kind = ChannelKind::AudioClip { sample };
    project.playlist.clips = vec![Clip {
        id: ClipId(1),
        track: project.playlist.tracks[0].id,
        start: Tick(0),
        length: Tick(100),
        source: ClipSource::Audio {
            channel,
            offset_frames: 0,
            audio: AudioClipParams {
                stretch: ClipStretch::from_source_tempo(studio_core::Bpm(100.0)),
                ..AudioClipParams::default()
            },
        },
        muted: false,
    }];
    let frames = 48_000 * seconds;
    let data: Vec<f32> = (0..frames * 2)
        .map(|index| ((index % 480) as f32 / 240.0 - 1.0) * 0.5)
        .collect();
    let mut pool = SamplePool::new();
    pool.insert(
        sample,
        Arc::new(SampleBuffer {
            sample_rate: 48_000,
            channels: 2,
            frames,
            data: data.into_boxed_slice(),
        }),
    );
    (project, pool)
}

#[test]
fn pending_stretches_warm_the_cache_for_the_next_compile() {
    let (project, pool) = fitted_clip(SampleId(9_001), 1);
    let pending = pending_stretches(&project, &pool);
    assert_eq!(pending.len(), 1, "the fitted clip needs one buffer");
    let stretched: Vec<_> = pending.into_iter().map(PendingStretch::run).collect();
    assert!(pending_stretches(&project, &pool).is_empty());
    let first = compile_song(&project, &pool, &ProcessorSlots::default());
    let again = compile_song(&project, &pool, &ProcessorSlots::default());
    assert_eq!(first.clip_buffers, stretched);
    assert!(Arc::ptr_eq(&first.clip_buffers[0], &again.clip_buffers[0]));
}

/// A song may play more stretched buffers than the cache keeps idle. Each
/// compile must still reuse all of them, or every edit stretches them again.
#[test]
fn an_edit_reuses_every_stretched_buffer_of_a_big_song() {
    let count = STRETCH_CACHE_IDLE_ENTRIES + 8;
    let (mut project, pool) = fitted_clip(SampleId(9_002), 1);
    let clip = project.playlist.clips[0];
    project.playlist.clips = (0..count)
        .map(|index| {
            let mut clip = clip;
            clip.id = ClipId(1 + index as u64);
            clip.start = Tick(index as u64 * 100);
            if let ClipSource::Audio { audio, .. } = &mut clip.source {
                audio.stretch = studio_core::ClipStretch::Ratio {
                    ppm: 1_100_000 + index as u32 * 1_000,
                };
            }
            clip
        })
        .collect();

    let pending = pending_stretches(&project, &pool);
    assert_eq!(pending.len(), count, "all of them can be made in advance");
    let stretched: Vec<_> = pending.into_iter().map(PendingStretch::run).collect();
    let mut song = compile_song(&project, &pool, &ProcessorSlots::default());
    drop(stretched);
    let source = pool.get(SampleId(9_002)).unwrap();
    for (index, buffer) in song.clip_buffers.iter().enumerate() {
        let ratio = 1.1 + index as f64 * 0.001;
        assert_eq!(**buffer, studio_media::time_stretch(source, ratio));
    }

    for volume in [0.5, 0.6, 0.7] {
        project.mixer.tracks[1].volume = volume;
        assert!(pending_stretches(&project, &pool).is_empty());
        let next = compile_song(&project, &pool, &ProcessorSlots::default());
        assert_eq!(next.clip_buffers.len(), count);
        for (before, after) in song.clip_buffers.iter().zip(&next.clip_buffers) {
            assert!(Arc::ptr_eq(before, after));
        }
        song = next;
    }
}

/// UI-thread time after Fit to tempo on a 3-minute stereo clip: before,
/// the poll's compile stretched inline; now it lists the pending stretch,
/// runs it in the background, then compiles from the cache.
/// `cargo test -p studio-project --release fit_tempo_ui_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn fit_tempo_ui_timing() {
    const SECONDS: usize = 180;
    let ms = |started: std::time::Instant| started.elapsed().as_secs_f64() * 1000.0;

    let (project, pool) = fitted_clip(SampleId(9_101), SECONDS);
    let started = std::time::Instant::now();
    std::hint::black_box(compile_song(&project, &pool, &ProcessorSlots::default()));
    let before = ms(started);

    let (project, pool) = fitted_clip(SampleId(9_102), SECONDS);
    let started = std::time::Instant::now();
    let pending = pending_stretches(&project, &pool);
    let list = ms(started);
    let started = std::time::Instant::now();
    let stretched: Vec<_> = pending.into_iter().map(PendingStretch::run).collect();
    let background = ms(started);
    let started = std::time::Instant::now();
    std::hint::black_box(compile_song(&project, &pool, &ProcessorSlots::default()));
    let compile = ms(started);
    drop(stretched);
    println!(
        "before: compile {before:.2} ms on UI | after: list {list:.3} ms + compile {compile:.3} ms on UI, stretch {background:.2} ms in background"
    );
}

#[test]
fn send_and_slot_targets_resolve_to_engine_positions() {
    use studio_core::{
        Automation, AutomationTarget, EffectSlot, MixerSend, ProcessorKey, RenderAutomationTarget,
        SlotAutomation,
    };
    use studio_plugin::{ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};

    let mut project = Project::new_default();
    let delay = ProcessorConfig::new(ProcessorId::new(builtin::DELAY_ID));
    let effects: Vec<_> = (0..2)
        .map(|_| EffectSlot::new(project.allocate_effect_slot_id(), delay.clone()))
        .collect();
    project.mixer.tracks[3].effects = effects.clone();
    project.mixer.tracks[3].effects[0].enabled = false;
    project.mixer.tracks[1].sends = vec![MixerSend::audio(MixerTrackIndex(2), 1.0)];
    let mut host = crate::ProcessorHost::new(
        std::sync::Arc::new(Registry::with_builtins()),
        ProcessSetup {
            sample_rate: 48_000,
            max_block_frames: 512,
        },
    );
    host.sync(&project);
    assert!(
        host.slots()
            .get(ProcessorKey::Effect(effects[1].id))
            .is_some()
    );

    let targets = [
        AutomationTarget::SendLevel {
            track: MixerTrackIndex(1),
            to: MixerTrackIndex(2),
        },
        AutomationTarget::EffectSlot {
            slot: effects[1].id,
            param: SlotAutomation::Mix,
        },
        AutomationTarget::EffectSlot {
            slot: effects[0].id,
            param: SlotAutomation::Enabled,
        },
        // No such send: skipped.
        AutomationTarget::SendLevel {
            track: MixerTrackIndex(1),
            to: MixerTrackIndex(4),
        },
    ];
    for (index, target) in targets.into_iter().enumerate() {
        let id = project.allocate_automation_id();
        let name = format!("Lane {index}");
        project
            .automation
            .push(Automation::flat(id, name, target, 0.5, Tick(96)));
        let clip = automation_clip(&mut project, id, 0, 96);
        project.playlist.clips.push(clip);
    }
    let song = compile_song(&project, &SamplePool::new(), host.slots());
    let lanes: Vec<_> = song
        .automation
        .iter()
        .map(|lane| (lane.target, lane.value_at(10.0)))
        .collect();
    assert_eq!(
        lanes,
        [
            (
                RenderAutomationTarget::MixerSend { track: 1, to: 2 },
                Some(f64::from(studio_core::MIXER_SEND_LEVEL_MAX) / 2.0)
            ),
            (
                RenderAutomationTarget::EffectMix { track: 3, index: 1 },
                Some(0.5)
            ),
            (
                RenderAutomationTarget::EffectEnabled { track: 3, index: 0 },
                Some(0.5)
            ),
        ]
    );
}

#[test]
fn a_channel_loop_repeats_its_first_steps_across_the_pattern() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    project.patterns[0].length = PatternLength::Steps(8);
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![note(1, 0, false), note(2, 24, false), note(3, 96, false)],
    }];
    let starts = |project: &Project| {
        compile_song(project, &SamplePool::default(), &ProcessorSlots::default()).patterns[0]
            .notes
            .iter()
            .map(|note| note.start.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(starts(&project), vec![0, 24, 96]);
    // A 3-step loop plays steps 0 and 1 at 0, 3 and 6; step 4 is past it.
    project.channels[0].loop_steps = Some(3);
    assert_eq!(starts(&project), vec![0, 24, 72, 96, 144, 168]);
    project.channels[0].loop_steps = Some(8);
    assert_eq!(starts(&project), vec![0, 24, 96]);
}

#[test]
fn an_accent_plays_louder() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let mut accented = note(1, 0, false);
    accented.velocity = 0.5;
    accented.expr.accent = true;
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![accented],
    }];
    let song = compile_song(&project, &SamplePool::default(), &ProcessorSlots::default());
    let velocity = song.patterns[0].notes[0].velocity;
    assert!((velocity - (0.5 + studio_core::ACCENT_VELOCITY_BOOST)).abs() < 1e-6);
}

#[test]
fn a_channel_time_shift_plays_its_notes_late() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    project.patterns[0].length = PatternLength::Steps(4);
    project.patterns[0].lanes = vec![PatternLane {
        channel,
        notes: vec![note(1, 0, false), note(2, 84, false)],
    }];
    project.channels[0].voice.time_shift = 0.5;
    let song = compile_song(&project, &SamplePool::default(), &ProcessorSlots::default());
    let starts: Vec<_> = song.patterns[0].notes.iter().map(|n| n.start.0).collect();
    assert_eq!(starts, vec![12, 95], "the last note stays in the pattern");
}

/// Overlapping clips of one target become spans that each end where the next
/// begins, and clips left with no time are dropped.
#[test]
fn overlapping_automation_clips_are_cut_where_the_next_starts() {
    use studio_core::{Automation, AutomationTarget};

    let mut project = Project::new_default();
    project.playlist.clips.clear();
    let id = project.allocate_automation_id();
    let tempo = Automation::flat(id, "Tempo", AutomationTarget::Tempo, 0.5, Tick(960));
    project.automation.push(tempo);
    let mut seed = 7_u64;
    let mut next = |below: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % below
    };
    for _ in 0..300 {
        let (start, length) = (next(2_000), next(200));
        let clip = automation_clip(&mut project, id, start, length);
        project.playlist.clips.push(clip);
    }
    let mut clips = project.playlist.clips.clone();
    clips.sort_by_key(|clip| (clip.start, clip.id));
    let starts = clips.iter().skip(1).map(|clip| clip.start);
    let expected: Vec<_> = clips
        .iter()
        .zip(starts.chain([Tick(u64::MAX)]))
        .map(|(clip, next)| (clip.start, clip.start.saturating_add(clip.length).min(next)))
        .filter(|(start, end)| end > start)
        .collect();

    let song = compile_song(&project, &SamplePool::new(), &ProcessorSlots::default());
    let spans: Vec<_> = song.automation[0]
        .spans
        .iter()
        .map(|span| (span.start, span.end))
        .collect();
    assert_eq!(spans, expected);
    assert_eq!(tempo_map(&project), song.tempo_map);
    project.automation.clear();
    assert!(!tempo_map(&project).is_automated());
}

/// Compile time of a long arrangement whose patterns carry their own
/// envelopes: 8 tracks of 40 clips, each looping a one-bar pattern 16 times.
/// `cargo test -p studio-project --release --lib automation_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn automation_timing() {
    const RUNS: usize = 9;
    let project = looped_envelopes(8, 40, 16);
    let median = |work: &dyn Fn()| {
        let mut times: Vec<f64> = (0..RUNS)
            .map(|_| {
                let started = std::time::Instant::now();
                work();
                started.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[RUNS / 2]
    };
    let pool = SamplePool::new();
    let song = median(&|| {
        std::hint::black_box(compile_song(&project, &pool, &ProcessorSlots::default()));
    });
    let map = median(&|| {
        std::hint::black_box(tempo_map(&project));
    });
    println!("compile {song:.3} ms | tempo map {map:.3} ms");
}

/// A project of `tracks` playlist tracks, each with its own one-bar pattern
/// that automates a mixer volume, in `clips` clips of `loops` bars.
fn looped_envelopes(tracks: usize, clips: u64, loops: u64) -> Project {
    use studio_core::{Automation, AutomationTarget, MixerAutomation};

    let mut project = Project::new_default();
    project.playlist.clips.clear();
    let mut pattern = project.patterns[0].clone();
    pattern.lanes.clear();
    project.patterns.clear();
    for index in 0..tracks {
        pattern.id = project.allocate_pattern_id();
        project.patterns.push(pattern.clone());
        let bar = pattern.length_ticks(project.time_signature).0;
        let target = AutomationTarget::MixerTrack {
            track: MixerTrackIndex(1 + index as u16),
            param: MixerAutomation::Volume,
        };
        let id = project.allocate_automation_id();
        let mut automation = Automation::flat(id, "Pump", target, 0.5, Tick(bar));
        automation.pattern = Some(pattern.id);
        project.automation.push(automation);
        for clip in 0..clips {
            let id = project.allocate_clip_id();
            project.playlist.clips.push(Clip {
                id,
                track: project.playlist.tracks[index].id,
                start: Tick(clip * loops * bar),
                length: Tick(loops * bar),
                source: ClipSource::Pattern {
                    pattern: pattern.id,
                    offset: Tick::ZERO,
                },
                muted: false,
            });
        }
    }
    project
}
