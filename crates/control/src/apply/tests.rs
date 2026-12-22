#![allow(clippy::panic, reason = "test")]

use studio_core::time::ticks_per_step;
use studio_core::{
    ChannelId, ChannelKind, ClipSource, EditError, MixerTrackIndex, Project, TEMPO_MAX, Tick,
};
use studio_project::History;

use super::*;
use crate::command::*;
use crate::config::MAX_BATCH_COMMANDS;
use crate::error::{ControlError, Invalid};
use crate::model::{
    AutomationTargetSpec, EncoderModeSpec, GlideSpec, LinkActionSpec, LinkCurveSpec,
    LinkSourceSpec, LinkTargetSpec, MpeModeSpec, ProcessorOwner,
};
use crate::query::{Query, query};
use crate::test_support::*;
use crate::view::Response;

fn snapshot(project: &Project) -> Response {
    query(project, Query::Snapshot).unwrap()
}

#[test]
fn sampler_channel_reuses_pool_sample() {
    let dir = tempfile::tempdir().unwrap();
    let kick = write_wav(dir.path(), "kick.wav", 4_800);
    let mut project = Project::new_default();
    let first = add_sampler(&mut project, &kick);
    let second = add_sampler(&mut project, &kick);
    assert_ne!(first, second);
    assert_eq!(project.samples.len(), 1);
    let channel = project.channel(first).unwrap();
    assert_eq!(channel.name, "kick");
    assert!(matches!(
        channel.kind,
        ChannelKind::Sampler {
            sample: Some(_),
            ..
        }
    ));
}

#[test]
fn rejects_missing_or_relative_sample_paths() {
    let mut project = Project::new_default();
    let before = project.clone();
    for path in ["relative.wav", "/no/such/file.wav"] {
        let result = apply(
            &mut project,
            Command::AddSamplerChannel {
                name: None,
                sample: path.into(),
                mixer_track: None,
                root_key: None,
            },
        );
        assert!(matches!(
            result,
            Err(ControlError::Invalid(Invalid::SamplePath(_)))
        ));
    }
    assert_eq!(project.channels, before.channels);
}

#[test]
fn out_of_range_values_leave_the_project_unchanged() {
    let mut project = Project::new_default();
    let before = snapshot(&project);
    let channel = project.channels[0].id;
    let bad = [
        Command::SetTempo {
            bpm: TEMPO_MAX + 1.0,
        },
        Command::SetTempo { bpm: f64::NAN },
        Command::SetTimeSignature {
            numerator: 4,
            denominator: 3,
        },
        Command::SetChannel {
            channel,
            setting: ChannelSetting::Volume(2.0),
        },
        Command::SetChannel {
            channel,
            setting: ChannelSetting::Pan(f32::INFINITY),
        },
        Command::SetMixerTrack {
            track: MixerTrackIndex(1),
            setting: MixerSetting::Volume(-0.5),
        },
        Command::SetMixerTrack {
            track: MixerTrackIndex(200),
            setting: MixerSetting::Muted(true),
        },
        Command::SetMixerTrack {
            track: MixerTrackIndex(1),
            setting: MixerSetting::StereoSeparation(1.5),
        },
        Command::SetMixerTrack {
            track: MixerTrackIndex(1),
            setting: MixerSetting::StereoSeparation(f32::NAN),
        },
    ];
    for command in bad {
        assert!(apply(&mut project, command.clone()).is_err(), "{command:?}");
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn steps_toggle_root_key_notes() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[0].id;
    let steps = [true, false, false, false, true, false, false, false];
    let response = run(
        &mut project,
        Command::SetSteps {
            pattern,
            channel,
            steps: steps.to_vec(),
            velocity: None,
        },
    );
    let Response::StepsSet { added, removed } = response else {
        panic!("unexpected {response:?}");
    };
    assert_eq!((added.len(), removed), (2, 0));
    let again = run(
        &mut project,
        Command::SetSteps {
            pattern,
            channel,
            steps: vec![true, false, false, false, false],
            velocity: Some(1.0),
        },
    );
    assert_eq!(
        again,
        Response::StepsSet {
            added: Vec::new(),
            removed: 1
        }
    );
    let lane = project.pattern(pattern).unwrap().lane(channel).unwrap();
    assert_eq!(lane.notes.len(), 1);
    assert_eq!(lane.notes[0].length, ticks_per_step());
}

#[test]
fn write_notes_replace_lane_and_clear_range() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[1].id;
    let note = |start, key| NoteSpec {
        start: Tick(start),
        length: Tick(48),
        key,
        velocity: None,
        pan: None,
        ..Default::default()
    };
    let write = |notes: Vec<NoteSpec>, mode| Command::WriteNotes {
        pattern,
        channel,
        notes,
        mode,
    };
    run(
        &mut project,
        write(vec![note(0, 60), note(96, 64)], WriteMode::Add),
    );
    let replaced = run(
        &mut project,
        write(
            vec![note(0, 67), note(192, 69), note(384, 71)],
            WriteMode::ReplaceLane,
        ),
    );
    assert!(
        matches!(replaced, Response::NotesWritten { removed: 2, ref notes } if notes.len() == 3)
    );
    let cleared = run(
        &mut project,
        Command::ClearNotes {
            pattern,
            channel,
            selection: NoteSelection::Range {
                start: Tick(100),
                end: Tick(400),
            },
        },
    );
    assert_eq!(cleared, Response::NotesCleared { removed: 2 });
    let lane = project.pattern(pattern).unwrap().lane(channel).unwrap();
    assert_eq!(lane.notes.iter().map(|n| n.key).collect::<Vec<_>>(), [67]);
}

#[test]
fn recorded_command_undoes_as_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let kick = write_wav(dir.path(), "kick.wav", 4_800);
    let mut project = Project::new_default();
    let mut history = History::default();
    let before = snapshot(&project);
    let command = Command::AddSamplerChannel {
        name: Some("Kick 2".into()),
        sample: kick,
        mixer_track: Some(MixerTrackIndex(3)),
        root_key: None,
    };
    apply_recorded(&mut project, &mut history, command).unwrap();
    assert_eq!(history.undo_len(), 1);
    assert_eq!(project.samples.len(), 1);
    history.undo(&mut project).unwrap();
    assert_eq!(snapshot(&project), before);
    assert!(project.samples.is_empty());
}

#[test]
fn plan_only_allocates_ids() {
    let mut project = Project::new_default();
    let before = snapshot(&project);
    let planned = plan(
        &mut project,
        Command::CreatePattern {
            name: Some("Verse".into()),
            color: None,
            length_steps: Some(32),
            index: None,
        },
    )
    .unwrap();
    assert_eq!(snapshot(&project), before);
    studio_core::apply(&mut project, planned.edit).unwrap();
    assert_eq!(project.patterns.last().unwrap().name, "Verse");
}

#[test]
fn failed_batch_rolls_back_earlier_commands() {
    let mut project = Project::new_default();
    let before = snapshot(&project);
    let result = apply_batch(
        &mut project,
        None,
        vec![
            Command::SetTempo { bpm: 140.0 },
            Command::DeletePattern {
                pattern: studio_core::PatternId(9_999),
            },
        ],
    );
    assert!(matches!(
        result,
        Err(ControlError::NotFound {
            kind: "pattern",
            id: 9_999,
            ..
        })
    ));
    assert_eq!(snapshot(&project), before);
}

#[test]
fn unknown_ids_list_the_valid_ones() {
    let mut project = Project::new_default();
    let channels: Vec<String> = project
        .channels
        .iter()
        .map(|channel| channel.id.0.to_string())
        .collect();
    let error = apply(
        &mut project,
        Command::DeleteChannel {
            channel: ChannelId(9_999),
        },
    )
    .err()
    .map(|error| error.to_string())
    .unwrap_or_default();
    assert_eq!(
        error,
        format!(
            "channel 9999 not found; valid channel ids: {}",
            channels.join(", ")
        )
    );
}

#[test]
fn a_bad_list_entry_names_its_index_and_value() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[0].id;
    let note = |velocity| NoteSpec {
        start: Tick(0),
        length: Tick(24),
        key: 60,
        velocity: Some(velocity),
        pan: None,
        ..Default::default()
    };
    let error = apply(
        &mut project,
        Command::WriteNotes {
            pattern,
            channel,
            notes: vec![note(0.5), note(1.5)],
            mode: WriteMode::Add,
        },
    )
    .err()
    .map(|error| error.to_string())
    .unwrap_or_default();
    assert_eq!(error, "notes[1]: velocity 1.5 is outside 0..=1");
}

#[test]
fn batch_undoes_as_one_step() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let before = snapshot(&project);
    let applied = apply_batch(
        &mut project,
        Some("Arrange".into()),
        vec![
            Command::SetTempo { bpm: 128.0 },
            Command::AddPlaylistTrack {
                name: None,
                index: None,
            },
        ],
    )
    .unwrap();
    let undo = applied.undo.unwrap();
    assert_eq!(undo.label.0, "Arrange");
    history.record(undo.label, undo.inverse);
    history.undo(&mut project).unwrap();
    assert_eq!(snapshot(&project), before);
}

#[test]
fn batches_past_the_command_limit_are_refused_unchanged() {
    let mut project = Project::new_default();
    let before = project.clone();
    let tempo = || Command::SetTempo { bpm: 128.0 };
    let error = apply_batch(&mut project, None, vec![tempo(); MAX_BATCH_COMMANDS + 1])
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert_eq!(
        error,
        "a batch of 10001 commands is over the limit of 10000; split it into several batches"
    );
    assert_eq!(project, before);
    assert!(apply_batch(&mut project, None, vec![tempo(); MAX_BATCH_COMMANDS]).is_ok());
}

#[test]
fn pattern_clips_default_to_pattern_length() {
    let mut project = Project::new_default();
    let pattern = create_pattern(&mut project);
    run(
        &mut project,
        Command::SetPattern {
            pattern,
            setting: PatternSetting::LengthSteps(Some(32)),
        },
    );
    let track = first_track(&project);
    let placed = run(
        &mut project,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick(0),
                length: None,
            }],
        },
    );
    let Response::ClipsPlaced { clips } = placed else {
        panic!("unexpected {placed:?}");
    };
    let clip = project.clip(clips[0]).unwrap();
    assert_eq!(clip.length, Tick(32 * ticks_per_step().0));
    assert!(matches!(clip.source, ClipSource::Pattern { .. }));
    let second = project.playlist.tracks[1].id;
    run(
        &mut project,
        Command::MoveClips {
            moves: vec![ClipMove {
                clip: clips[0],
                start: Tick(384),
                track: Some(second),
            }],
        },
    );
    let moved = project.clip(clips[0]).unwrap();
    assert_eq!((moved.start, moved.track), (Tick(384), second));
    let resize = |length| Command::ResizeClips {
        resizes: vec![ClipResize {
            clip: clips[0],
            length,
        }],
    };
    run(&mut project, resize(Tick(1536)));
    let resized = project.clip(clips[0]).unwrap();
    assert_eq!((resized.start, resized.length), (Tick(384), Tick(1536)));
    assert!(apply(&mut project, resize(Tick::ZERO)).is_err());
}

#[test]
fn sends_effects_and_params() {
    let mut project = Project::new_default();
    let one = MixerTrackIndex(1);
    let two = MixerTrackIndex(2);
    run(
        &mut project,
        Command::SetMixerSend {
            track: one,
            to: two,
            level: 0.5,
            sidechain: None,
        },
    );
    assert_eq!(project.mixer.tracks[1].sends.len(), 1);
    assert!(!project.mixer.tracks[1].sends[0].sidechain);
    let looped = apply(
        &mut project,
        Command::SetMixerSend {
            track: two,
            to: one,
            level: 0.5,
            sidechain: None,
        },
    );
    assert!(matches!(
        looped,
        Err(ControlError::Edit(EditError::MixerCycle(_)))
    ));
    // A sidechain send counts as an edge too, so it cannot close a loop.
    let looped = apply(
        &mut project,
        Command::SetMixerSend {
            track: two,
            to: one,
            level: 0.5,
            sidechain: Some(true),
        },
    );
    assert!(matches!(
        looped,
        Err(ControlError::Edit(EditError::MixerCycle(_)))
    ));
    run(
        &mut project,
        Command::SetMixerSend {
            track: one,
            to: two,
            level: 0.8,
            sidechain: Some(true),
        },
    );
    assert!(project.mixer.tracks[1].sends[0].sidechain);
    // A level change without the flag keeps the send a sidechain send.
    run(
        &mut project,
        Command::SetMixerSend {
            track: one,
            to: two,
            level: 0.6,
            sidechain: None,
        },
    );
    assert_eq!(
        project.mixer.tracks[1].sends,
        vec![studio_core::MixerSend {
            to: two,
            level: 0.6,
            sidechain: true,
        }]
    );
    run(
        &mut project,
        Command::SetMixerSend {
            track: one,
            to: two,
            level: 0.0,
            sidechain: None,
        },
    );
    assert!(project.mixer.tracks[1].sends.is_empty());

    let added = run(
        &mut project,
        Command::AddEffect {
            track: one,
            processor: studio_plugin::builtin::REVERB_ID.into(),
            index: None,
        },
    );
    let Response::EffectAdded { slot } = added else {
        panic!("unexpected {added:?}");
    };
    run(
        &mut project,
        Command::SetEffect {
            slot,
            setting: EffectSetting::Mix(0.25),
        },
    );
    run(
        &mut project,
        Command::SetProcessorParam {
            owner: ProcessorOwner::Effect { slot },
            param: 0,
            value: Some(0.5),
        },
    );
    let effect = project.effect(slot).unwrap();
    assert_eq!(effect.mix, 0.25);
    assert_eq!(effect.processor.state.params.len(), 1);
}

#[test]
fn stereo_tools_fx_master_and_unmute_all() {
    let mut project = Project::new_default();
    let one = MixerTrackIndex(1);
    for setting in [
        MixerSetting::PhaseInverted(true),
        MixerSetting::SwapStereo(true),
        MixerSetting::StereoSeparation(-1.0),
        MixerSetting::EffectsBypassed(true),
        MixerSetting::Muted(true),
    ] {
        run(
            &mut project,
            Command::SetMixerTrack {
                track: one,
                setting,
            },
        );
    }
    run(
        &mut project,
        Command::SetMixerTrack {
            track: MixerTrackIndex(2),
            setting: MixerSetting::Solo(true),
        },
    );
    let track = &project.mixer.tracks[1];
    assert!(track.phase_inverted && track.swap_stereo && track.effects_bypassed);
    assert_eq!(track.stereo_separation, -1.0);
    run(&mut project, Command::UnmuteAllMixerTracks);
    assert!(
        project
            .mixer
            .tracks
            .iter()
            .all(|track| !track.muted && !track.solo)
    );
    // Nothing left to clear is still a valid command.
    run(&mut project, Command::UnmuteAllMixerTracks);
}

#[test]
fn effect_slots_move_replace_and_rename() {
    let mut project = Project::new_default();
    let one = MixerTrackIndex(1);
    let add = |project: &mut Project, processor: &str| {
        let added = run(
            project,
            Command::AddEffect {
                track: one,
                processor: processor.into(),
                index: None,
            },
        );
        let Response::EffectAdded { slot } = added else {
            panic!("unexpected {added:?}");
        };
        slot
    };
    let reverb = add(&mut project, studio_plugin::builtin::REVERB_ID);
    let delay = add(&mut project, studio_plugin::builtin::DELAY_ID);
    run(
        &mut project,
        Command::MoveEffect {
            slot: delay,
            index: 0,
        },
    );
    let order = |project: &Project| {
        project.mixer.tracks[1]
            .effects
            .iter()
            .map(|slot| slot.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&project), [delay, reverb]);
    assert!(matches!(
        apply(
            &mut project,
            Command::MoveEffect {
                slot: delay,
                index: 2,
            },
        ),
        Err(ControlError::Invalid(Invalid::EffectIndex(2, 2)))
    ));
    run(
        &mut project,
        Command::SetEffect {
            slot: reverb,
            setting: EffectSetting::Mix(0.4),
        },
    );
    run(
        &mut project,
        Command::ReplaceEffect {
            slot: reverb,
            processor: studio_plugin::builtin::DELAY_ID.into(),
        },
    );
    let replaced = project.effect(reverb).unwrap();
    assert_eq!(
        replaced.processor.processor.0,
        studio_plugin::builtin::DELAY_ID
    );
    assert_eq!(replaced.mix, 0.4);
    assert_eq!(order(&project), [delay, reverb]);
    run(
        &mut project,
        Command::SetEffect {
            slot: reverb,
            setting: EffectSetting::Name("  Echo  ".into()),
        },
    );
    assert_eq!(
        project.effect(reverb).unwrap().name.as_deref(),
        Some("Echo")
    );
    run(
        &mut project,
        Command::SetEffect {
            slot: reverb,
            setting: EffectSetting::Name(String::new()),
        },
    );
    assert_eq!(project.effect(reverb).unwrap().name, None);
}

#[test]
fn automation_with_clip() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let track = first_track(&project);
    let point = |time, value| PointSpec {
        time: Tick(time),
        value,
        curve: None,
        tension: None,
    };
    let too_few = apply(
        &mut project,
        Command::CreateAutomation {
            name: None,
            target: AutomationTargetSpec::ChannelVolume { channel },
            points: vec![point(0, 0.5)],
            place: None,
            pattern: None,
        },
    );
    assert!(matches!(
        too_few,
        Err(ControlError::Invalid(Invalid::TooFewPoints(_)))
    ));
    let created = run(
        &mut project,
        Command::CreateAutomation {
            name: Some("Fade".into()),
            target: AutomationTargetSpec::ChannelVolume { channel },
            points: vec![point(768, 0.0), point(0, 1.0)],
            place: Some(ClipPlacement {
                track,
                start: Tick(0),
            }),
            pattern: None,
        },
    );
    let Response::AutomationCreated {
        automation,
        clip: Some(clip),
    } = created
    else {
        panic!("unexpected {created:?}");
    };
    assert_eq!(project.clip(clip).unwrap().length, Tick(768));
    assert_eq!(
        project.automation(automation).unwrap().points[0].time,
        Tick(0)
    );
    let pattern = project.patterns[0].id;
    let both = apply(
        &mut project,
        Command::CreateAutomation {
            name: None,
            target: AutomationTargetSpec::ChannelPan { channel },
            points: vec![point(0, 0.0), point(96, 1.0)],
            place: Some(ClipPlacement {
                track,
                start: Tick(0),
            }),
            pattern: Some(pattern),
        },
    );
    assert!(matches!(
        both,
        Err(ControlError::Invalid(Invalid::PatternEnvelopeClip))
    ));
    let owned = run(
        &mut project,
        Command::CreateAutomation {
            name: None,
            target: AutomationTargetSpec::ChannelPan { channel },
            points: vec![point(0, 0.0), point(96, 1.0)],
            place: None,
            pattern: Some(pattern),
        },
    );
    let Response::AutomationCreated {
        automation,
        clip: None,
    } = owned
    else {
        panic!("unexpected {owned:?}");
    };
    assert_eq!(
        project.automation(automation).unwrap().pattern,
        Some(pattern)
    );
}

#[test]
fn refused_batch_restores_the_id_counter() {
    let mut project = Project::new_default();
    let ids = project.id_counter();
    let result = apply_batch(
        &mut project,
        None,
        vec![
            Command::CreatePattern {
                name: Some("Verse".into()),
                color: None,
                length_steps: None,
                index: None,
            },
            Command::DeletePattern {
                pattern: studio_core::PatternId(9_999),
            },
        ],
    );
    assert!(result.is_err());
    assert_eq!(project.id_counter(), ids);
}

#[test]
fn audio_clips_use_probes_read_ahead() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(dir.path(), "loop.wav", RATE);
    let place = || Command::PlaceAudioClip {
        track: first_track(&Project::new_default()),
        sample: path.clone(),
        start: Tick(0),
        length: None,
        mixer_track: None,
    };
    let length = |response: Response| match response {
        Response::AudioClipPlaced { length, .. } => length,
        other => panic!("{other:?}"),
    };

    let mut probes = probe_audio_clips(&[place()]);
    let real = probes.get(&path).unwrap().clone();
    let mut project = Project::new_default();
    let read_ahead = length(
        apply_probed(&mut project, place(), &probes)
            .unwrap()
            .response,
    );
    let mut project = Project::new_default();
    let inline = length(apply(&mut project, place()).unwrap().response);
    assert_eq!(read_ahead, inline);

    // A doctored probe proves the main thread does not read the file again.
    probes.get_mut(&path).unwrap().duration_secs = real.duration_secs * 2.0;
    let mut project = Project::new_default();
    let doctored = length(
        apply_probed(&mut project, place(), &probes)
            .unwrap()
            .response,
    );
    assert!(doctored.0 > inline.0 * 3 / 2, "{doctored:?} vs {inline:?}");
}

#[test]
fn write_notes_sets_expression_and_get_pattern_reports_it() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[1].id;
    let slide = NoteSpec {
        start: Tick(0),
        length: Tick(48),
        key: 60,
        release: Some(0.2),
        mod_x: Some(0.3),
        mod_y: Some(0.7),
        glide: Some(GlideSpec::Slide),
        color: Some(5),
        bend: vec![(0, 0.0), (48, -2.5)],
        timbre: vec![(12, 0.75)],
        ..Default::default()
    };
    let plain = NoteSpec {
        start: Tick(96),
        length: Tick(48),
        key: 60,
        ..Default::default()
    };
    run(
        &mut project,
        Command::WriteNotes {
            pattern,
            channel,
            notes: vec![slide, plain],
            mode: WriteMode::Add,
        },
    );
    let Response::Pattern(detail) = query(&project, Query::Pattern { pattern }).unwrap() else {
        panic!("expected a pattern");
    };
    let notes = &detail.lanes[0].notes;
    assert_eq!(
        (notes[0].release, notes[0].mod_x, notes[0].mod_y),
        (0.2, 0.3, 0.7)
    );
    assert_eq!((notes[0].glide, notes[0].color), (GlideSpec::Slide, 5));
    assert_eq!(notes[0].bend, [(0, 0.0), (48, -2.5)]);
    assert!(notes[0].pressure.is_empty());
    assert_eq!(notes[0].timbre, [(12, 0.75)]);
    assert!(notes[1].bend.is_empty());
    assert_eq!(notes[1].glide, GlideSpec::Off);
    assert_eq!(notes[1].release, studio_core::DEFAULT_NOTE_RELEASE);
}

#[test]
fn write_notes_rejects_bad_expression() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[1].id;
    let base = NoteSpec {
        length: Tick(24),
        key: 60,
        ..Default::default()
    };
    for spec in [
        NoteSpec {
            release: Some(1.5),
            ..base.clone()
        },
        NoteSpec {
            mod_x: Some(-0.1),
            ..base.clone()
        },
        NoteSpec {
            mod_y: Some(f32::NAN),
            ..base.clone()
        },
        NoteSpec {
            bend: vec![(0, 97.0)],
            ..base.clone()
        },
        NoteSpec {
            timbre: vec![(24, 0.1), (24, 0.2)],
            ..base.clone()
        },
        NoteSpec {
            color: Some(studio_core::NOTE_COLOR_GROUPS),
            ..base.clone()
        },
    ] {
        let command = Command::WriteNotes {
            pattern,
            channel,
            notes: vec![spec.clone()],
            mode: WriteMode::Add,
        };
        assert!(apply(&mut project, command).is_err(), "{spec:?}");
    }
}

#[test]
fn patterns_insert_at_an_index_and_move() {
    let mut project = Project::new_default();
    let first = project.patterns[0].id;
    let Response::PatternCreated { pattern: inserted } = run(
        &mut project,
        Command::CreatePattern {
            name: None,
            color: None,
            length_steps: None,
            index: Some(0),
        },
    ) else {
        panic!("pattern");
    };
    let ids: Vec<_> = project.patterns.iter().map(|pattern| pattern.id).collect();
    assert_eq!(ids, [inserted, first]);
    // Numbered after the last pattern, not by position.
    assert_eq!(project.patterns[0].name, "Pattern 2");

    run(
        &mut project,
        Command::MovePattern {
            pattern: inserted,
            to: 1,
        },
    );
    let ids: Vec<_> = project.patterns.iter().map(|pattern| pattern.id).collect();
    assert_eq!(ids, [first, inserted]);

    let before = snapshot(&project);
    let past_end = apply(
        &mut project,
        Command::MovePattern {
            pattern: inserted,
            to: 2,
        },
    );
    assert!(
        matches!(
            past_end,
            Err(ControlError::Edit(EditError::IndexOutOfRange(2)))
        ),
        "{past_end:?}"
    );
    assert_eq!(snapshot(&project), before);
}

#[test]
fn playlist_arrangement_commands_round_trip_through_undo() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let pattern = project.patterns[0].id;
    let track = project.playlist.tracks[0].id;
    let Response::TrackAdded { track: inserted } = apply_recorded(
        &mut project,
        &mut history,
        Command::AddPlaylistTrack {
            name: Some("Drums".into()),
            index: Some(0),
        },
    )
    .unwrap() else {
        panic!("track not added");
    };
    assert_eq!(project.playlist.tracks[0].id, inserted);
    apply_recorded(
        &mut project,
        &mut history,
        Command::SetPlaylistTrack {
            track,
            setting: PlaylistTrackSetting::Mode(crate::model::TrackModeSpec::Audio),
        },
    )
    .unwrap();
    assert_eq!(
        project.track(track).unwrap().mode,
        studio_core::TrackMode::Audio
    );
    history.undo(&mut project).unwrap();
    assert_eq!(
        project.track(track).unwrap().mode,
        studio_core::TrackMode::Normal
    );
    let Response::ClipsPlaced { clips } = apply(
        &mut project,
        Command::PlacePatternClips {
            clips: vec![PatternClipSpec {
                track,
                pattern,
                start: Tick::ZERO,
                length: None,
            }],
        },
    )
    .unwrap()
    .response
    else {
        panic!("clips not placed");
    };
    let Response::ClipsMadeUnique { clips: unique } = apply(
        &mut project,
        Command::MakeClipsUnique {
            clips: clips.clone(),
        },
    )
    .unwrap()
    .response
    else {
        panic!("not made unique");
    };
    let crate::view::ClipSourceView::Pattern { pattern: copy, .. } = unique[0].source else {
        panic!("pattern clip changed kind");
    };
    assert_ne!(copy, pattern);
    apply(
        &mut project,
        Command::SetClipSource {
            clip: clips[0],
            source: crate::view::ClipSourceView::Pattern {
                pattern,
                offset: Tick(48),
            },
        },
    )
    .unwrap();
    assert_eq!(
        project.clip(clips[0]).unwrap().source,
        ClipSource::Pattern {
            pattern,
            offset: Tick(48),
        }
    );
    let length = project.clip(clips[0]).unwrap().length;
    let Response::ClipsChopped { clips: pieces } = apply(
        &mut project,
        Command::ChopClips {
            clips: vec![clips[0]],
            grid: crate::model::ChopGridSpec::Beat,
        },
    )
    .unwrap()
    .response
    else {
        panic!("clips not chopped");
    };
    let beat = studio_core::time::ticks_per_signature_beat(project.time_signature);
    assert_eq!(pieces.len() as u64, length.0 / beat.0);
    assert_eq!(pieces[0].id, clips[0]);
    assert_eq!(pieces[1].start, beat);
    assert!(matches!(
        apply(
            &mut project,
            Command::ChopClips {
                clips: vec![clips[0]],
                grid: crate::model::ChopGridSpec::Bar,
            },
        ),
        Err(ControlError::Invalid(Invalid::NothingToChop))
    ));
    let Response::MarkerAdded { marker } = apply(
        &mut project,
        Command::AddTimeMarker {
            at: Tick(384),
            name: None,
        },
    )
    .unwrap()
    .response
    else {
        panic!("marker not added");
    };
    apply(
        &mut project,
        Command::SetTimeMarker {
            marker,
            name: Some("Drop".into()),
            at: Some(Tick(768)),
            action: Some(crate::model::MarkerActionSpec::Pause),
            signature: Some("7/8".into()),
        },
    )
    .unwrap();
    assert_eq!(
        project.playlist.markers[0].action,
        studio_core::MarkerAction::Pause
    );
    assert_eq!(
        project.playlist.markers[0].signature,
        Some(studio_core::TimeSignature {
            numerator: 7,
            denominator: 8
        })
    );
    for bad in ["7/9", "seven", "0/4"] {
        let refused = apply(
            &mut project,
            Command::SetTimeMarker {
                marker,
                name: None,
                at: None,
                action: None,
                signature: Some(bad.into()),
            },
        );
        assert!(
            matches!(
                refused,
                Err(ControlError::Invalid(Invalid::TimeSignature(..)))
            ),
            "{bad}"
        );
    }
    apply(
        &mut project,
        Command::SetTimeMarker {
            marker,
            name: None,
            at: None,
            action: None,
            signature: Some("none".into()),
        },
    )
    .unwrap();
    assert_eq!(project.playlist.markers[0].signature, None);
    assert_eq!(project.playlist.markers[0].name, "Drop");
    assert_eq!(project.playlist.markers[0].at, Tick(768));
    assert!(matches!(
        apply(
            &mut project,
            Command::SetLoopRegion {
                start: Tick(96),
                end: Tick(96),
            },
        ),
        Err(ControlError::Invalid(Invalid::EmptyRange { .. }))
    ));
    apply(
        &mut project,
        Command::SetLoopRegion {
            start: Tick(0),
            end: Tick(384),
        },
    )
    .unwrap();
    let Response::Snapshot(view) = snapshot(&project) else {
        panic!("no snapshot");
    };
    assert_eq!(view.markers.len(), 1);
    assert_eq!(
        view.markers[0].action,
        crate::model::MarkerActionSpec::Pause
    );
    assert_eq!(view.loop_region.map(|region| region.end), Some(Tick(384)));
    apply(&mut project, Command::ClearLoopRegion).unwrap();
    apply(&mut project, Command::DeleteTimeMarker { marker }).unwrap();
    assert!(matches!(
        apply(&mut project, Command::DeleteTimeMarker { marker }),
        Err(ControlError::Edit(EditError::MarkerNotFound(_)))
    ));
    assert_eq!(project.playlist.loop_region, None);
    let Ok(Applied {
        response: Response::TrackAdded { track: clone },
        ..
    }) = apply(
        &mut project,
        Command::ClonePlaylistTrack { track: inserted },
    )
    else {
        unreachable!("clone_playlist_track answers track_added");
    };
    let row = project.track_index(inserted).map(|row| row + 1);
    assert_eq!(project.track_index(clone), row);
    apply(
        &mut project,
        Command::DeletePlaylistTrack { track: inserted },
    )
    .unwrap();
    assert!(project.track(inserted).is_none());
}

#[test]
fn loop_steps_groups_and_step_transforms_are_checked() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let first = project.channels[0].id;
    let set = |project: &mut Project, setting| {
        apply(
            project,
            Command::SetChannel {
                channel: first,
                setting,
            },
        )
    };
    set(&mut project, ChannelSetting::LoopSteps(Some(5))).unwrap();
    assert_eq!(project.channel(first).unwrap().loop_steps, Some(5));
    assert!(matches!(
        set(&mut project, ChannelSetting::LoopSteps(Some(0))),
        Err(ControlError::Invalid(Invalid::LoopSteps(0)))
    ));
    assert!(matches!(
        set(
            &mut project,
            ChannelSetting::LoopSteps(Some(studio_core::MAX_LOOP_STEPS + 1))
        ),
        Err(ControlError::Invalid(Invalid::LoopSteps(_)))
    ));
    set(&mut project, ChannelSetting::Group(Some(" Drums ".into()))).unwrap();
    assert_eq!(
        project.channel(first).unwrap().group.as_deref(),
        Some("Drums")
    );
    set(&mut project, ChannelSetting::Group(Some("  ".into()))).unwrap();
    assert_eq!(project.channel(first).unwrap().group, None);
    assert!(matches!(
        set(&mut project, ChannelSetting::Group(Some("x".repeat(40)))),
        Err(ControlError::Invalid(Invalid::ChannelGroup))
    ));
    let random = |density| Command::TransformSteps {
        pattern,
        channel: first,
        transform: StepOpSpec::Randomize {
            seed: 9,
            density: Some(density),
            velocity: None,
        },
        key: None,
    };
    let built = apply(&mut project, random(1.0)).unwrap();
    let Response::StepsSet { added, .. } = built.response else {
        panic!("unexpected {:?}", built.response);
    };
    assert_eq!(added.len(), 5, "randomize fills only the channel's loop");
    assert!(matches!(
        apply(&mut project, random(1.5)),
        Err(ControlError::Invalid(Invalid::StepDensity(_)))
    ));
}

#[test]
fn rack_commands_clone_move_fill_route_and_swing() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let first = project.channels[0].id;
    let count = project.channels.len();

    let filled = apply(
        &mut project,
        Command::FillSteps {
            pattern,
            channel: first,
            every: 4,
            offset: 0,
            velocity: None,
            key: None,
        },
    )
    .unwrap();
    let Response::StepsSet { added, removed } = filled.response else {
        panic!("unexpected {:?}", filled.response);
    };
    assert_eq!((added.len(), removed), (4, 0));
    assert!(matches!(
        apply(
            &mut project,
            Command::FillSteps {
                pattern,
                channel: first,
                every: 0,
                offset: 0,
                velocity: None,
                key: None,
            },
        ),
        Err(ControlError::Invalid(Invalid::ZeroFillSpacing))
    ));
    assert!(matches!(
        apply(
            &mut project,
            Command::FillSteps {
                pattern,
                channel: first,
                every: 4,
                offset: 4,
                velocity: None,
                key: None,
            },
        ),
        Err(ControlError::Invalid(Invalid::FillOffset {
            offset: 4,
            every: 4
        }))
    ));

    let keyed = apply(
        &mut project,
        Command::FillSteps {
            pattern,
            channel: first,
            every: 4,
            offset: 2,
            velocity: None,
            key: Some(38),
        },
    )
    .unwrap();
    let Response::StepsSet { added, removed } = keyed.response else {
        panic!("unexpected {:?}", keyed.response);
    };
    assert_eq!((added.len(), removed), (4, 0), "steps on another key stay");
    let lane = project.pattern(pattern).unwrap().lane(first).unwrap();
    assert_eq!(lane.notes.iter().filter(|note| note.key == 38).count(), 4);
    assert!(matches!(
        apply(
            &mut project,
            Command::FillSteps {
                pattern,
                channel: first,
                every: 4,
                offset: 0,
                velocity: None,
                key: Some(128),
            },
        ),
        Err(ControlError::Invalid(Invalid::Key(128)))
    ));

    let cloned = apply(&mut project, Command::CloneChannel { channel: first }).unwrap();
    let Response::ChannelAdded { channel: copy, .. } = cloned.response else {
        panic!("unexpected {:?}", cloned.response);
    };
    assert_eq!(project.channels[1].id, copy);
    assert_eq!(
        project
            .pattern(pattern)
            .unwrap()
            .lane(copy)
            .unwrap()
            .notes
            .len(),
        8,
        "the clone keeps both keys' steps"
    );

    apply(
        &mut project,
        Command::MoveChannel {
            channel: copy,
            index: count,
        },
    )
    .unwrap();
    assert_eq!(project.channels.last().unwrap().id, copy);
    assert!(matches!(
        apply(
            &mut project,
            Command::MoveChannel {
                channel: copy,
                index: count + 1,
            },
        ),
        Err(ControlError::Invalid(Invalid::RackPosition(_)))
    ));

    let routed = apply(
        &mut project,
        Command::AssignFreeMixerTrack { channel: copy },
    )
    .unwrap();
    assert_eq!(
        routed.response,
        Response::MixerTrackAssigned {
            channel: copy,
            track: MixerTrackIndex(1),
        }
    );

    apply(&mut project, Command::SetSwing { amount: 0.5 }).unwrap();
    assert_eq!(project.swing, 0.5);
    assert!(matches!(
        apply(&mut project, Command::SetSwing { amount: 2.0 }),
        Err(ControlError::Invalid(Invalid::Swing(_)))
    ));
}

#[test]
fn set_mpe_changes_only_the_given_fields() {
    let mut project = Project::new_default();
    let set = |mode, members, bend_range| Command::SetMpe {
        mode,
        members,
        bend_range,
    };
    run(&mut project, set(Some(MpeModeSpec::Lower), Some(7), None));
    run(&mut project, set(None, None, Some(24)));
    let Response::Info(info) = query(&project, Query::Info).unwrap() else {
        panic!("expected info");
    };
    assert_eq!(
        (info.mpe.mode, info.mpe.members, info.mpe.bend_range),
        (MpeModeSpec::Lower, 7, 24)
    );
    for bad in [set(None, Some(16), None), set(None, None, Some(0))] {
        assert!(matches!(
            apply(&mut project, bad),
            Err(ControlError::Invalid(Invalid::Mpe))
        ));
    }
}

#[test]
fn peak_controllers_are_created_linked_set_and_deleted() {
    let mut project = Project::new_default();
    let volume = AutomationTargetSpec::MixerVolume {
        track: MixerTrackIndex(3),
    };
    let Response::PeakControllerCreated { controller } = run(
        &mut project,
        Command::CreatePeakController {
            source: MixerTrackIndex(1),
            name: None,
            targets: vec![volume, volume],
        },
    ) else {
        panic!("expected a created controller");
    };
    let created = project.controller(controller).unwrap();
    assert_eq!(created.name, "Peak Controller 1");
    assert_eq!(created.targets.len(), 1);

    run(
        &mut project,
        Command::LinkPeakController {
            controller,
            target: AutomationTargetSpec::Tempo,
        },
    );
    // Linking again changes nothing.
    run(
        &mut project,
        Command::LinkPeakController {
            controller,
            target: AutomationTargetSpec::Tempo,
        },
    );
    assert_eq!(project.controller(controller).unwrap().targets.len(), 2);
    run(
        &mut project,
        Command::SetPeakController {
            controller,
            setting: PeakControllerSetting::Volume(-0.5),
        },
    );
    assert_eq!(
        project
            .controller(controller)
            .and_then(|c| c.as_peak())
            .map(|peak| peak.volume),
        Some(-0.5)
    );
    let out_of_range = apply(
        &mut project,
        Command::SetPeakController {
            controller,
            setting: PeakControllerSetting::Base(2.0),
        },
    );
    assert!(matches!(
        out_of_range,
        Err(ControlError::Invalid(Invalid::PeakSetting { .. }))
    ));
    let missing_target = apply(
        &mut project,
        Command::LinkPeakController {
            controller,
            target: AutomationTargetSpec::ChannelVolume {
                channel: ChannelId(999),
            },
        },
    );
    assert!(missing_target.is_err());
    run(
        &mut project,
        Command::UnlinkPeakController {
            controller,
            target: volume,
        },
    );
    let Response::Snapshot(snapshot) = snapshot(&project) else {
        panic!("expected a snapshot");
    };
    let targets: Vec<_> = snapshot.controllers[0]
        .targets
        .iter()
        .map(|link| link.target)
        .collect();
    assert_eq!(targets, vec![AutomationTargetSpec::Tempo]);
    run(&mut project, Command::DeletePeakController { controller });
    assert!(project.controllers.is_empty());
    let gone = apply(&mut project, Command::DeletePeakController { controller });
    assert!(matches!(gone, Err(ControlError::NotFound { .. })));
}

fn create_internal(project: &mut Project, kind: ControllerKindSpec) -> studio_core::ControllerId {
    match run(
        project,
        Command::CreateInternalController {
            kind,
            name: None,
            targets: Vec::new(),
        },
    ) {
        Response::ControllerCreated { controller }
        | Response::PeakControllerCreated { controller } => controller,
        other => panic!("expected a created controller, got {other:?}"),
    }
}

fn set_internal(
    project: &mut Project,
    controller: studio_core::ControllerId,
    setting: ControllerSetting,
) -> Result<Response, ControlError> {
    apply(
        project,
        Command::SetInternalController {
            controller,
            setting,
        },
    )
    .map(|applied| applied.response)
}

#[test]
fn internal_controllers_of_every_kind_are_created_set_and_linked() {
    use studio_core::ControllerKind;

    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let xy = create_internal(&mut project, ControllerKindSpec::Xy);
    assert_eq!(project.controller(xy).unwrap().name, "X-Y Controller 1");
    set_internal(&mut project, xy, ControllerSetting::X(0.2)).unwrap();
    // Y links to master volume over half the knob range.
    run(
        &mut project,
        Command::LinkInternalController {
            controller: xy,
            target: AutomationTargetSpec::MixerVolume {
                track: MixerTrackIndex(0),
            },
            output: 1,
            min: Some(0.25),
            max: Some(0.75),
            curve: None,
        },
    );
    let link = project.controller(xy).unwrap().targets[0];
    assert_eq!((link.output, link.min, link.max), (1, 0.25, 0.75));
    // Linking again changes the range in place.
    run(
        &mut project,
        Command::LinkInternalController {
            controller: xy,
            target: AutomationTargetSpec::MixerVolume {
                track: MixerTrackIndex(0),
            },
            output: 0,
            min: None,
            max: Some(0.5),
            curve: Some(0.5),
        },
    );
    let targets = &project.controller(xy).unwrap().targets;
    assert_eq!(targets.len(), 1);
    assert_eq!(
        (targets[0].output, targets[0].max, targets[0].curve),
        (0, 0.5, 0.5)
    );
    let no_output = apply(
        &mut project,
        Command::LinkInternalController {
            controller: xy,
            target: AutomationTargetSpec::Tempo,
            output: 2,
            min: None,
            max: None,
            curve: None,
        },
    );
    assert!(matches!(
        no_output,
        Err(ControlError::Invalid(Invalid::ControllerOutput {
            output: 2,
            outputs: 2
        }))
    ));
    let wrong = set_internal(
        &mut project,
        xy,
        ControllerSetting::Expression("a".to_owned()),
    );
    assert!(matches!(
        wrong,
        Err(ControlError::Invalid(Invalid::ControllerSetting {
            setting: "expression",
            kind: "xy"
        }))
    ));

    let formula = create_internal(
        &mut project,
        ControllerKindSpec::Formula {
            expression: Some("a * b".to_owned()),
        },
    );
    set_internal(&mut project, formula, ControllerSetting::B(0.5)).unwrap();
    let broken = set_internal(
        &mut project,
        formula,
        ControllerSetting::Expression("a +".to_owned()),
    );
    assert!(matches!(
        broken,
        Err(ControlError::Invalid(Invalid::Formula(_)))
    ));
    let lfo_on_formula = set_internal(
        &mut project,
        formula,
        ControllerSetting::Lfo(LfoSpec {
            shape: LfoShapeSpec::Saw,
            speed_hz: None,
            sync_beats: Some(1.0),
            amount: 0.5,
        }),
    );
    assert!(lfo_on_formula.is_err());

    let envelope = create_internal(&mut project, ControllerKindSpec::Envelope { channel });
    set_internal(
        &mut project,
        envelope,
        ControllerSetting::Points(vec![
            PointSpec {
                time: Tick(96),
                value: 0.0,
                curve: None,
                tension: None,
            },
            PointSpec {
                time: Tick(0),
                value: 1.0,
                curve: None,
                tension: None,
            },
        ]),
    )
    .unwrap();
    let ControllerKind::Envelope(settings) = &project.controller(envelope).unwrap().kind else {
        panic!("expected an envelope");
    };
    // Points are sorted, and the old sustain index past the end is dropped.
    assert_eq!(settings.points[0].value, 1.0);
    assert_eq!(settings.sustain, None);
    assert!(set_internal(&mut project, envelope, ControllerSetting::Sustain(Some(5))).is_err());
    set_internal(
        &mut project,
        envelope,
        ControllerSetting::Lfo(LfoSpec {
            shape: LfoShapeSpec::Triangle,
            speed_hz: Some(4.0),
            sync_beats: None,
            amount: 0.25,
        }),
    )
    .unwrap();

    let keyboard = create_internal(&mut project, ControllerKindSpec::Keyboard { channel });
    set_internal(&mut project, keyboard, ControllerSetting::KeyLow(48)).unwrap();
    let empty = set_internal(&mut project, keyboard, ControllerSetting::KeyHigh(40));
    assert!(matches!(
        empty,
        Err(ControlError::Invalid(Invalid::KeyRange {
            low: 48,
            high: 40
        }))
    ));

    let Response::Snapshot(snapshot) = snapshot(&project) else {
        panic!("expected a snapshot");
    };
    let kinds: Vec<_> = snapshot
        .controllers
        .iter()
        .map(|view| serde_json::to_value(view).unwrap()["kind"].clone())
        .collect();
    assert_eq!(kinds, ["xy", "formula", "envelope", "keyboard"]);
    assert_eq!(
        snapshot.controllers[2].lfo.map(|lfo| lfo.amount),
        Some(0.25)
    );
    run(
        &mut project,
        Command::DeleteInternalController {
            controller: formula,
        },
    );
    assert_eq!(project.controllers.len(), 3);
}

fn add_kit_channel(project: &mut Project, processor: &str) -> ChannelId {
    match run(
        project,
        Command::AddInstrumentChannel {
            name: None,
            processor: processor.into(),
            mixer_track: None,
            preset: None,
        },
    ) {
        Response::ChannelAdded { channel, .. } => channel,
        other => panic!("expected channel_added, got {other:?}"),
    }
}

#[test]
fn root_key_on_an_instrument_points_at_fill_steps_key() {
    let mut project = Project::new_default();
    let drums = add_kit_channel(&mut project, studio_plugin::builtin::DRUMS_ID);
    let error = apply(
        &mut project,
        Command::SetChannel {
            channel: drums,
            setting: ChannelSetting::RootKey(36),
        },
    )
    .unwrap_err();
    assert!(matches!(
        error,
        ControlError::Invalid(Invalid::RootKeyNeedsSampler)
    ));
    assert!(error.to_string().contains("fill_steps"), "{error}");
}

#[test]
fn slicer_loads_a_loop_and_dumps_notes_on_the_slices() {
    use studio_plugin::builtin::{SLICER_ID, SlicerLoop};
    let dir = tempfile::tempdir().unwrap();
    let path = write_click_loop(dir.path(), "clicks.wav");
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: 120.0 });
    let pattern = create_pattern(&mut project);
    let channel = add_kit_channel(&mut project, SLICER_ID);
    let Response::LoopSliced { starts_secs, .. } = run(
        &mut project,
        Command::LoadSlicerLoop {
            channel,
            sample: Some(path.clone()),
            slicing: SliceSpec::default(),
        },
    ) else {
        panic!("expected loop_sliced");
    };
    assert_eq!(starts_secs.len(), 4, "{starts_secs:?}");
    for (index, start) in starts_secs.iter().enumerate() {
        assert!(
            (start - index as f64 * 0.25).abs() < 0.005,
            "{starts_secs:?}"
        );
    }
    let blob = &project
        .channel(channel)
        .unwrap()
        .processor()
        .unwrap()
        .state
        .blob;
    assert_eq!(SlicerLoop::from_blob(blob).unwrap().starts.len(), 4);

    let Response::NotesWritten { notes, removed } = run(
        &mut project,
        Command::DumpSlices {
            pattern,
            channel,
            shuffle: None,
        },
    ) else {
        panic!("expected notes_written");
    };
    assert_eq!((notes.len(), removed), (4, 0));
    let lane = project.pattern(pattern).unwrap().lane(channel).unwrap();
    // 120 BPM: a quarter second is 48 ticks.
    for (index, note) in lane.notes.iter().enumerate() {
        assert!(note.start.0.abs_diff(index as u64 * 48) <= 1, "{note:?}");
        assert_eq!(note.key, 60 + index as u8);
    }

    let grid = run(
        &mut project,
        Command::LoadSlicerLoop {
            channel,
            sample: Some(path.clone()),
            slicing: SliceSpec::Grid { slices: 8 },
        },
    );
    assert!(matches!(grid, Response::LoopSliced { starts_secs, .. } if starts_secs.len() == 8));
    let refused = apply(
        &mut project,
        Command::LoadSlicerLoop {
            channel,
            sample: Some(path.clone()),
            slicing: SliceSpec::Grid { slices: 0 },
        },
    );
    assert!(matches!(
        refused,
        Err(ControlError::Invalid(Invalid::SliceCount(0)))
    ));
    let sampler = project.channels[0].id;
    let wrong = apply(
        &mut project,
        Command::DumpSlices {
            pattern,
            channel: sampler,
            shuffle: None,
        },
    );
    assert!(matches!(
        wrong,
        Err(ControlError::Edit(EditError::WrongInstrument(..)))
    ));
}

#[test]
fn a_loaded_loop_is_cut_again_by_transients_beats_and_markers() {
    use studio_plugin::ParamId;
    use studio_plugin::builtin::SLICER_ID;
    let dir = tempfile::tempdir().unwrap();
    let path = write_click_loop(dir.path(), "clicks.wav");
    let mut project = Project::new_default();
    run(&mut project, Command::SetTempo { bpm: 120.0 });
    let channel = add_kit_channel(&mut project, SLICER_ID);
    let cut = |sample: Option<&std::path::PathBuf>, slicing: SliceSpec| Command::LoadSlicerLoop {
        channel,
        sample: sample.cloned(),
        slicing,
    };
    assert!(matches!(
        apply(&mut project, cut(None, SliceSpec::default())),
        Err(ControlError::Edit(EditError::NoSlices(_)))
    ));
    let mut slice = |sample: Option<&std::path::PathBuf>, slicing: SliceSpec| match run(
        &mut project,
        cut(sample, slicing),
    ) {
        Response::LoopSliced {
            starts_secs, bpm, ..
        } => (starts_secs, bpm),
        other => panic!("expected loop_sliced, got {other:?}"),
    };
    // Four clicks a quarter second apart; at least 0.4 s keeps two.
    let apart = SliceSpec::Onsets {
        sensitivity: Some(0.5),
        min_length_ms: Some(400.0),
    };
    assert_eq!(slice(Some(&path), apart).0.len(), 2);
    // Half a beat at 120 BPM is a quarter second. The one second loop is too
    // short for its tempo to be detected, so the project's is used.
    for bpm in [None, Some(120.0)] {
        let beats = SliceSpec::Beats { beats: 0.5, bpm };
        assert_eq!(
            slice(None, beats),
            (vec![0.0, 0.25, 0.5, 0.75], Some(120.0))
        );
    }
    let owner = ProcessorOwner::Channel { channel };
    run(
        &mut project,
        Command::SetProcessorParam {
            owner,
            param: 9,
            value: Some(3.0),
        },
    );
    // A marker added before slice 2 moves its pitch (id 9) to slice 3 (13).
    let markers = SliceSpec::Markers {
        starts_secs: vec![0.0, 0.1, 0.25, 0.5, 0.75],
    };
    let before = project.clone();
    run(&mut project, cut(None, markers));
    let state = &project.channel(channel).unwrap().processor().unwrap().state;
    assert_eq!(state.param(ParamId(9)), None);
    assert_eq!(state.param(ParamId(13)), Some(3.0));
    let Response::Snapshot(snapshot) = snapshot(&project) else {
        panic!("expected a snapshot");
    };
    let shown = snapshot.channels.iter().find(|shown| shown.id == channel);
    assert_eq!(shown.unwrap().slices_secs, [0.0, 0.1, 0.25, 0.5, 0.75]);

    project = before;
    for (slicing, message) in [
        (
            SliceSpec::Markers {
                starts_secs: vec![0.0, 9.0],
            },
            "slice start 9 s is outside the loop",
        ),
        (
            SliceSpec::Markers {
                starts_secs: Vec::new(),
            },
            "slice count 0",
        ),
        (
            SliceSpec::Beats {
                beats: 0.0,
                bpm: None,
            },
            "slicing beats 0 is outside",
        ),
        (
            SliceSpec::Onsets {
                sensitivity: Some(f32::NAN),
                min_length_ms: None,
            },
            "slicing sensitivity NaN is outside",
        ),
    ] {
        let error = apply(&mut project, cut(None, slicing)).unwrap_err();
        assert!(error.to_string().contains(message), "{error}");
    }
}

#[test]
fn drum_pad_samples_load_per_pad_and_layer() {
    use studio_plugin::builtin::{PADS_ID, PadKit};
    let dir = tempfile::tempdir().unwrap();
    let snare = write_wav(dir.path(), "snare.wav", 4_800);
    let mut project = Project::new_default();
    let channel = add_kit_channel(&mut project, PADS_ID);
    for layer in [None, Some(1)] {
        let done = run(
            &mut project,
            Command::LoadDrumPad {
                channel,
                pad: 2,
                sample: snare.clone(),
                layer,
            },
        );
        assert_eq!(done, Response::Done);
    }
    let blob = &project
        .channel(channel)
        .unwrap()
        .processor()
        .unwrap()
        .state
        .blob;
    let kit = PadKit::from_blob(blob).unwrap();
    assert_eq!(kit.pads[2].layers.len(), 2);
    assert_eq!(kit.pad_name(2).as_deref(), Some("snare.wav"));
    let refused = apply(
        &mut project,
        Command::LoadDrumPad {
            channel,
            pad: 16,
            sample: snare,
            layer: None,
        },
    );
    assert!(matches!(
        refused,
        Err(ControlError::Edit(EditError::Pad(_)))
    ));
}

#[test]
fn set_impulse_loads_a_file_and_keeps_the_other_params() {
    use studio_core::ProcessorKey;
    use studio_plugin::ParamId;
    use studio_plugin::builtin::{CONVOLVER_ID, IMPULSE_FILE, ImpulseSettings};

    let dir = tempfile::tempdir().unwrap();
    let impulse = write_wav(dir.path(), "space.wav", 4_800);
    let mut project = Project::new_default();
    let added = |project: &mut Project, processor: &str| {
        let command = Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: processor.into(),
            index: None,
        };
        match apply(project, command).unwrap().response {
            Response::EffectAdded { slot } => slot,
            other => panic!("{other:?}"),
        }
    };
    let slot = added(&mut project, CONVOLVER_ID);
    let wet = Command::SetProcessorParam {
        owner: ProcessorOwner::Effect { slot },
        param: 3,
        value: Some(0.9),
    };
    apply(&mut project, wet).unwrap();
    let load = Command::SetEffectImpulse {
        slot,
        file: Some(impulse.clone()),
        stretch: None,
    };
    apply(&mut project, load).unwrap();
    let stretch = Command::SetEffectImpulse {
        slot,
        file: None,
        stretch: Some(0.75),
    };
    apply(&mut project, stretch).unwrap();
    let config = project.processor(ProcessorKey::Effect(slot)).unwrap();
    let settings = ImpulseSettings::from_blob(&config.state.blob).unwrap();
    assert_eq!(settings.file, Some(impulse.clone()));
    assert_eq!(settings.stretch, 0.75);
    assert_eq!(config.state.param(ParamId(0)), Some(IMPULSE_FILE as f64));
    assert_eq!(config.state.param(ParamId(3)), Some(0.9));

    let before = project.clone();
    let reverb = added(&mut project, studio_plugin::builtin::REVERB_ID);
    let wrong = [
        (slot, None, None),
        (slot, None, Some(4.0)),
        (slot, None, Some(f64::NAN)),
        (slot, Some(dir.path().join("missing.wav")), None),
        (reverb, None, Some(1.0)),
    ];
    let with_reverb = project.clone();
    for (slot, file, stretch) in wrong {
        let command = Command::SetEffectImpulse {
            slot,
            file,
            stretch,
        };
        assert!(matches!(
            apply(&mut project, command),
            Err(ControlError::Invalid(
                Invalid::NoImpulseChange
                    | Invalid::Stretch(_)
                    | Invalid::SamplePath(_)
                    | Invalid::NotAConvolver(_)
            ))
        ));
    }
    assert_eq!(project, with_reverb);
    assert_ne!(project, before);
}

#[test]
fn set_stutter_pattern_edits_one_pattern_and_keeps_the_rest() {
    use studio_core::ProcessorKey;
    use studio_plugin::ParamId;
    use studio_plugin::builtin::{REVERB_ID, STUTTER_ID, StutterPatterns};
    let mut project = Project::new_default();
    let added = |project: &mut Project, processor: &str| {
        let command = Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: processor.into(),
            index: None,
        };
        match apply(project, command).unwrap().response {
            Response::EffectAdded { slot } => slot,
            other => panic!("{other:?}"),
        }
    };
    let slot = added(&mut project, STUTTER_ID);
    let mix = Command::SetProcessorParam {
        owner: ProcessorOwner::Effect { slot },
        param: 0,
        value: Some(0.5),
    };
    apply(&mut project, mix).unwrap();
    let volume = vec![[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]];
    let draw = Command::SetStutterPattern {
        slot,
        pattern: 4,
        volume: Some(lists(&volume)),
        time: None,
    };
    apply(&mut project, draw).unwrap();
    let config = project.processor(ProcessorKey::Effect(slot)).unwrap();
    let bank = StutterPatterns::from_blob(&config.state.blob).unwrap();
    let factory = StutterPatterns::factory();
    assert_eq!(bank.get(3).unwrap().volume, volume);
    assert_eq!(bank.get(3).unwrap().time, factory.get(3).unwrap().time);
    assert_eq!(bank.get(0), factory.get(0));
    assert_eq!(config.state.param(ParamId(0)), Some(0.5));

    let reverb = added(&mut project, REVERB_ID);
    let line = Some(vec![[0.0, 0.0], [1.0, 1.0]]);
    let wrong = [
        (slot, 0, line.clone(), None),
        (slot, 17, line.clone(), None),
        (slot, 1, None, None),
        (slot, 1, None, Some(vec![[0.0, 0.0]])),
        (slot, 1, Some(vec![[0.0, f32::NAN], [1.0, 1.0]]), None),
        (slot, 1, None, Some(vec![[0.6, 0.0], [0.4, 1.0]])),
        (reverb, 1, line, None),
    ];
    let before = project.clone();
    for (slot, pattern, volume, time) in wrong {
        let command = Command::SetStutterPattern {
            slot,
            pattern,
            volume: volume.as_deref().map(lists),
            time: time.as_deref().map(lists),
        };
        assert!(matches!(
            apply(&mut project, command),
            Err(ControlError::Invalid(
                Invalid::StutterPattern { .. }
                    | Invalid::NoStutterChange
                    | Invalid::StutterCurve { .. }
                    | Invalid::NotAStutter(_)
            ))
        ));
    }
    assert_eq!(project, before);
}

/// Points as the lists a command carries.
fn lists<const N: usize>(points: &[[f32; N]]) -> Vec<Vec<f32>> {
    points.iter().map(|point| point.to_vec()).collect()
}

#[test]
fn set_stutter_pattern_draws_slackline_slots_with_tension() {
    use studio_core::ProcessorKey;
    use studio_plugin::builtin::slackline::{Lane, SlacklineBank};
    use studio_plugin::builtin::{SLACKLINE_ID, STUTTER_ID};
    let mut project = Project::new_default();
    let mut added = |processor: &str| {
        let command = Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: processor.into(),
            index: None,
        };
        match apply(&mut project, command).unwrap().response {
            Response::EffectAdded { slot } => slot,
            other => panic!("{other:?}"),
        }
    };
    let (slot, reelcut) = (added(SLACKLINE_ID), added(STUTTER_ID));
    let time = vec![vec![0.0, 1.0], vec![1.0, 0.5, 0.25]];
    let draw = |slot, pattern, time| Command::SetStutterPattern {
        slot,
        pattern,
        volume: None,
        time: Some(time),
    };
    apply(&mut project, draw(slot, 36, time.clone())).unwrap();
    let config = project.processor(ProcessorKey::Effect(slot)).unwrap();
    let bank = SlacklineBank::from_blob(&config.state.blob).unwrap();
    let factory = SlacklineBank::factory();
    assert_eq!(
        bank.slots(Lane::Time)[35],
        [[0.0, 1.0, 0.0], [1.0, 0.5, 0.25]]
    );
    assert_eq!(
        bank.slots(Lane::Time)[..35],
        factory.slots(Lane::Time)[..35]
    );
    assert_eq!(bank.slots(Lane::Volume), factory.slots(Lane::Volume));

    let before = project.clone();
    for (slot, pattern, time, expected) in [
        (slot, 37, time.clone(), "pattern 37 is outside 1..=36"),
        (slot, 1, vec![vec![0.0], vec![1.0, 1.0]], "a point is"),
        (
            slot,
            1,
            vec![vec![0.0, 1.0], vec![1.0, 1.0, 3.0]],
            "tension 3",
        ),
        (reelcut, 1, time, "a point is [x, y], got"),
    ] {
        let error = apply(&mut project, draw(slot, pattern, time)).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
    assert_eq!(project, before);
}

fn midi_file(dir: &std::path::Path) -> std::path::PathBuf {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let second = project.channels[1].id;
    let pattern = project.patterns[0].id;
    for (lane, key) in [(channel, 60), (second, 36)] {
        apply(
            &mut project,
            Command::WriteNotes {
                pattern,
                channel: lane,
                notes: vec![NoteSpec {
                    start: Tick(96),
                    length: Tick(96),
                    key,
                    ..Default::default()
                }],
                mode: WriteMode::Add,
            },
        )
        .unwrap();
    }
    project.tempo = studio_core::Bpm(150.0);
    let path = dir.join("two.mid");
    studio_project::midi::save_midi(
        &project,
        studio_project::midi::MidiScope::Pattern(pattern),
        &path,
    )
    .unwrap();
    path
}

#[test]
fn midi_import_adds_channels_or_fills_one_piano_roll() {
    let dir = tempfile::tempdir().unwrap();
    let path = midi_file(dir.path());
    let mut project = Project::new_default();
    let channels_before = project.channels.len();
    let response = apply(
        &mut project,
        Command::ImportMidi {
            path: path.clone(),
            channel: None,
            pattern: None,
            processor: None,
            replace: false,
            set_tempo: None,
        },
    )
    .unwrap()
    .response;
    let Response::MidiImported {
        channels,
        notes,
        tempo_bpm,
        ..
    } = response
    else {
        panic!("unexpected {response:?}");
    };
    assert_eq!((channels.len(), notes), (2, 2));
    assert_eq!(project.channels.len(), channels_before + 2);
    assert!((tempo_bpm - 150.0).abs() < 0.01);
    assert!((project.tempo.0 - 150.0).abs() < 0.01);
    assert!(matches!(
        project.channel(channels[0]).unwrap().kind,
        ChannelKind::Instrument { .. }
    ));

    // Into one channel's piano roll, replacing what is there; tempo stays.
    let target = project.channels[0].id;
    let pattern = project.patterns[0].id;
    project.tempo = studio_core::Bpm(100.0);
    for _ in 0..2 {
        apply(
            &mut project,
            Command::ImportMidi {
                path: path.clone(),
                channel: Some(target),
                pattern: Some(pattern),
                processor: None,
                replace: true,
                set_tempo: None,
            },
        )
        .unwrap();
    }
    let lane = project.pattern(pattern).unwrap().lane(target).unwrap();
    assert_eq!(lane.notes.len(), 2, "replace kept the lane at one copy");
    assert_eq!(project.tempo.0, 100.0);

    let before = project.clone();
    for bad in [
        Command::ImportMidi {
            path: "relative.mid".into(),
            channel: None,
            pattern: None,
            processor: None,
            replace: false,
            set_tempo: None,
        },
        Command::ImportMidi {
            path: dir.path().join("missing.mid"),
            channel: None,
            pattern: None,
            processor: None,
            replace: false,
            set_tempo: None,
        },
        Command::ImportMidi {
            path: path.clone(),
            channel: Some(ChannelId(9999)),
            pattern: None,
            processor: None,
            replace: false,
            set_tempo: None,
        },
    ] {
        assert!(apply(&mut project, bad).is_err());
    }
    assert_eq!(project, before);
}

#[test]
fn controller_links_are_made_replaced_listed_and_removed() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let link = |cc, midi_channel, target: AutomationTargetSpec| {
        link_command(cc, midi_channel, target.into())
    };
    apply(
        &mut project,
        link(7, None, AutomationTargetSpec::ChannelVolume { channel }),
    )
    .unwrap();
    apply(&mut project, link(7, None, AutomationTargetSpec::Tempo)).unwrap();
    apply(
        &mut project,
        link(7, Some(1), AutomationTargetSpec::ChannelPan { channel }),
    )
    .unwrap();
    let Response::ControllerLinks { links } = query(&project, Query::ControllerLinks).unwrap()
    else {
        panic!("not links");
    };
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].target, AutomationTargetSpec::Tempo.into());
    assert_eq!(links[1].midi_channel, Some(1));
    assert!(links.iter().all(|link| link.target_exists));

    for bad in [
        link(128, None, AutomationTargetSpec::Tempo),
        link(1, Some(16), AutomationTargetSpec::Tempo),
        link(
            1,
            None,
            AutomationTargetSpec::ChannelVolume {
                channel: ChannelId(9999),
            },
        ),
        Command::UnlinkController {
            cc: 9,
            midi_channel: None,
            source: LinkSourceSpec::Cc,
        },
    ] {
        assert!(apply(&mut project, bad).is_err());
    }
    let mut history = History::default();
    apply_recorded(
        &mut project,
        &mut history,
        Command::UnlinkController {
            cc: 7,
            midi_channel: None,
            source: LinkSourceSpec::Cc,
        },
    )
    .unwrap();
    assert_eq!(project.controller_links.len(), 1);
    history.undo(&mut project).unwrap();
    assert_eq!(project.controller_links.len(), 2);

    // Deleting the channel leaves its link, which reports a missing target.
    apply(&mut project, Command::DeleteChannel { channel }).unwrap();
    let Response::ControllerLinks { links } = query(&project, Query::ControllerLinks).unwrap()
    else {
        panic!("not links");
    };
    assert!(!links[1].target_exists);
}

fn link_command(cc: u8, midi_channel: Option<u8>, target: LinkTargetSpec) -> Command {
    Command::LinkController {
        cc,
        midi_channel,
        target,
        source: LinkSourceSpec::Cc,
        min: None,
        max: None,
        curve: LinkCurveSpec::Linear,
        pickup: false,
        encoder: EncoderModeSpec::Absolute,
        feedback: false,
    }
}

#[test]
fn controller_links_keep_their_settings_and_reach_sends_and_transport() {
    let mut project = Project::new_default();
    let send = LinkTargetSpec::Action(LinkActionSpec::MixerSend {
        track: MixerTrackIndex(1),
        to: MixerTrackIndex(2),
    });
    let full = Command::LinkController {
        cc: 36,
        midi_channel: Some(9),
        target: send,
        source: LinkSourceSpec::Note,
        min: Some(0.25),
        max: Some(0.75),
        curve: LinkCurveSpec::Log,
        pickup: true,
        encoder: EncoderModeSpec::Absolute,
        feedback: true,
    };
    apply(&mut project, full).unwrap();
    apply(
        &mut project,
        link_command(
            36,
            Some(9),
            LinkTargetSpec::Action(LinkActionSpec::TransportPlay),
        ),
    )
    .unwrap();
    let bend = Command::LinkController {
        cc: 0,
        midi_channel: None,
        target: AutomationTargetSpec::Tempo.into(),
        source: LinkSourceSpec::PitchBend,
        min: None,
        max: None,
        curve: LinkCurveSpec::Inverted,
        pickup: false,
        encoder: EncoderModeSpec::Absolute,
        feedback: false,
    };
    apply(&mut project, bend).unwrap();
    let Response::ControllerLinks { links } = query(&project, Query::ControllerLinks).unwrap()
    else {
        panic!("not links");
    };
    assert_eq!(
        links.len(),
        3,
        "a note and a cc on 36 are different controls"
    );
    assert_eq!(links[0].source, LinkSourceSpec::Note);
    assert_eq!((links[0].min, links[0].max), (0.25, 0.75));
    assert_eq!(links[0].curve, LinkCurveSpec::Log);
    assert!(links[0].pickup);
    assert!(links[0].feedback);
    assert!(!links[2].feedback);
    assert_eq!(links[0].target, send);
    assert!(links.iter().all(|link| link.target_exists));

    let bad_settings = [
        Command::LinkController {
            cc: 1,
            midi_channel: None,
            target: AutomationTargetSpec::Tempo.into(),
            source: LinkSourceSpec::Note,
            min: None,
            max: None,
            curve: LinkCurveSpec::Linear,
            pickup: false,
            encoder: EncoderModeSpec::TwosComplement,
            feedback: false,
        },
        Command::LinkController {
            cc: 1,
            midi_channel: None,
            target: AutomationTargetSpec::Tempo.into(),
            source: LinkSourceSpec::Cc,
            min: Some(1.5),
            max: None,
            curve: LinkCurveSpec::Linear,
            pickup: false,
            encoder: EncoderModeSpec::Absolute,
            feedback: false,
        },
        link_command(
            1,
            None,
            LinkTargetSpec::Action(LinkActionSpec::MixerSend {
                track: MixerTrackIndex(1),
                to: MixerTrackIndex(99),
            }),
        ),
        Command::LinkController {
            cc: 1,
            midi_channel: None,
            target: LinkTargetSpec::Action(LinkActionSpec::TransportStop),
            source: LinkSourceSpec::Cc,
            min: None,
            max: None,
            curve: LinkCurveSpec::Linear,
            pickup: false,
            encoder: EncoderModeSpec::Absolute,
            feedback: true,
        },
    ];
    for bad in bad_settings {
        assert!(apply(&mut project, bad).is_err());
    }
    apply(
        &mut project,
        Command::UnlinkController {
            cc: 36,
            midi_channel: Some(9),
            source: LinkSourceSpec::Note,
        },
    )
    .unwrap();
    assert_eq!(project.controller_links.len(), 2);

    // The wire form of a send target and a transport button.
    let json = serde_json::json!({"op": "link_controller", "cc": 5,
        "target": {"target": "transport_record"}, "encoder": "binary_offset"});
    let command: Command = serde_json::from_value(json).unwrap();
    assert!(matches!(
        command,
        Command::LinkController {
            target: LinkTargetSpec::Action(LinkActionSpec::TransportRecord),
            encoder: EncoderModeSpec::BinaryOffset,
            ..
        }
    ));
    let json = serde_json::json!({"op": "link_controller", "cc": 5,
        "target": {"target": "mixer_volume", "track": 0}});
    let command: Command = serde_json::from_value(json).unwrap();
    assert!(matches!(
        command,
        Command::LinkController {
            target: LinkTargetSpec::Value(AutomationTargetSpec::MixerVolume { .. }),
            ..
        }
    ));
}

fn set(
    project: &mut Project,
    channel: ChannelId,
    setting: ChannelSetting,
) -> Result<(), ControlError> {
    apply(project, Command::SetChannel { channel, setting }).map(|_| ())
}

#[test]
fn voice_settings_change_one_rule_each_and_undo() {
    use crate::model::{ArpChordSpec, ArpDirectionSpec, ArpSpec};
    use studio_core::{ArpChord, ArpDirection};

    let mut project = Project::new_default();
    let mut history = History::default();
    let hat = project.channels[2].id;
    let before = snapshot(&project);
    for setting in [
        ChannelSetting::Cut(1),
        ChannelSetting::CutBy(1),
        ChannelSetting::Mono(true),
        ChannelSetting::Porta(true),
        ChannelSetting::SlideMs(250.0),
        ChannelSetting::Arp(ArpSpec {
            direction: Some(ArpDirectionSpec::UpDown),
            range: Some(2),
            chord: Some(ArpChordSpec::Minor7),
            ..ArpSpec::default()
        }),
        ChannelSetting::Arp(ArpSpec {
            gate: Some(0.25),
            ..ArpSpec::default()
        }),
    ] {
        let command = Command::SetChannel {
            channel: hat,
            setting,
        };
        apply_recorded(&mut project, &mut history, command).unwrap();
    }
    let voice = project.channel(hat).unwrap().voice;
    assert_eq!(
        (voice.cut, voice.cut_by, voice.mono, voice.porta),
        (1, 1, true, true)
    );
    assert_eq!(voice.slide_ms, 250.0);
    assert_eq!(voice.arp.direction, ArpDirection::UpDown);
    assert_eq!(voice.arp.range, 2);
    assert_eq!(voice.arp.chord, ArpChord::Minor7);
    assert_eq!(voice.arp.gate, 0.25, "a partial arp change keeps the rest");
    let Response::Snapshot(view) = snapshot(&project) else {
        panic!("not a snapshot");
    };
    let shown = view.channels[2].voice.unwrap();
    assert_eq!(shown.arp.direction, ArpDirectionSpec::UpDown);
    assert!(view.channels[0].voice.is_none());
    while history.undo_len() > 0 {
        history.undo(&mut project).unwrap();
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn voice_settings_out_of_range_are_rejected() {
    use crate::model::ArpSpec;

    let mut project = Project::new_default();
    let hat = project.channels[2].id;
    let before = snapshot(&project);
    for setting in [
        ChannelSetting::Cut(100),
        ChannelSetting::SlideMs(f32::NAN),
        ChannelSetting::SlideMs(9_000.0),
        ChannelSetting::Arp(ArpSpec {
            range: Some(0),
            ..ArpSpec::default()
        }),
        ChannelSetting::Arp(ArpSpec {
            time_ticks: Some(1),
            ..ArpSpec::default()
        }),
        ChannelSetting::Arp(ArpSpec {
            gate: Some(0.0),
            ..ArpSpec::default()
        }),
    ] {
        let result = set(&mut project, hat, setting.clone());
        assert!(
            matches!(
                result,
                Err(ControlError::Invalid(Invalid::VoiceSetting { .. }))
            ),
            "{setting:?}: {result:?}"
        );
    }
    assert_eq!(snapshot(&project), before);
}

#[test]
fn layer_channels_take_distinct_non_layer_children() {
    let mut project = Project::new_default();
    let kick = project.channels[0].id;
    let clap = project.channels[1].id;
    let added = apply(
        &mut project,
        Command::AddLayerChannel {
            name: None,
            children: vec![kick, clap],
        },
    )
    .unwrap();
    let Response::ChannelAdded { channel: layer, .. } = added.response else {
        panic!("not a channel");
    };
    let channel = project.channel(layer).unwrap();
    assert_eq!(channel.name, crate::config::LAYER_NAME);
    assert_eq!(channel.layer_children(), [kick, clap]);

    set(
        &mut project,
        layer,
        ChannelSetting::LayerChildren(vec![clap]),
    )
    .unwrap();
    assert_eq!(project.channel(layer).unwrap().layer_children(), [clap]);

    for children in [vec![layer], vec![kick, kick]] {
        let result = set(&mut project, layer, ChannelSetting::LayerChildren(children));
        assert!(matches!(
            result,
            Err(ControlError::Invalid(Invalid::LayerChild(_)))
        ));
    }
    let missing = set(
        &mut project,
        layer,
        ChannelSetting::LayerChildren(vec![ChannelId(999)]),
    );
    assert!(
        matches!(missing, Err(ControlError::NotFound { .. })),
        "{missing:?}"
    );
    let nested = apply(
        &mut project,
        Command::AddLayerChannel {
            name: Some("Outer".into()),
            children: vec![layer],
        },
    );
    assert!(matches!(
        nested,
        Err(ControlError::Invalid(Invalid::LayerChild(_)))
    ));
    let voiced = set(&mut project, layer, ChannelSetting::Mono(true));
    assert!(matches!(
        voiced,
        Err(ControlError::Invalid(Invalid::LayerVoice))
    ));
    let not_layer = set(
        &mut project,
        kick,
        ChannelSetting::LayerChildren(vec![clap]),
    );
    assert!(matches!(
        not_layer,
        Err(ControlError::Invalid(Invalid::NotALayer))
    ));

    let Response::Snapshot(view) = snapshot(&project) else {
        panic!("not a snapshot");
    };
    let shown = view.channels.iter().find(|c| c.id == layer).unwrap();
    assert_eq!(
        shown.source,
        crate::view::ChannelSource::Layer {
            children: vec![clap]
        }
    );
}

#[test]
fn load_preset_replaces_the_processor_state_as_one_undo_step() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let synth = add_kit_channel(&mut project, studio_plugin::builtin::SYNTH_ID);
    let owner = ProcessorOwner::Channel { channel: synth };
    let before = snapshot(&project);
    let id = "Instruments/Synth/Clean Sine Sub";
    apply_recorded(
        &mut project,
        &mut history,
        Command::LoadPreset {
            owner,
            preset: PresetSpec::Factory { id: id.into() },
        },
    )
    .unwrap();
    assert_eq!(history.undo_len(), 1);
    let entry = studio_plugin::find_factory_preset(id).unwrap();
    let expected = studio_plugin::build_factory_preset(entry).unwrap().config;
    assert_eq!(project.channel(synth).unwrap().processor(), Some(&expected));
    history.undo(&mut project).unwrap();
    assert_eq!(snapshot(&project), before);
}

#[test]
fn load_preset_refuses_another_processor_and_lists_compatible_ones() {
    let mut project = Project::new_default();
    let synth = add_kit_channel(&mut project, studio_plugin::builtin::SYNTH_ID);
    let before = project.clone();
    let result = apply(
        &mut project,
        Command::LoadPreset {
            owner: ProcessorOwner::Channel { channel: synth },
            preset: PresetSpec::Factory {
                id: "Instruments/Bass Drum/House Punch".into(),
            },
        },
    );
    let Err(ControlError::Invalid(error @ Invalid::PresetProcessor { .. })) = result else {
        panic!("unexpected {result:?}");
    };
    assert_eq!(
        ControlError::Invalid(error.clone()).code(),
        crate::ErrorCode::InvalidArgument
    );
    assert!(
        error
            .to_string()
            .contains("Instruments/Synth/Clean Sine Sub"),
        "{error}"
    );
    assert_eq!(project.channels, before.channels);
    for preset in [
        PresetSpec::Factory {
            id: "Instruments/Synth/Nope".into(),
        },
        PresetSpec::File {
            path: "relative.ospreset".into(),
        },
        PresetSpec::File {
            path: "/no/such/file.ospreset".into(),
        },
    ] {
        let result = apply(
            &mut project,
            Command::LoadPreset {
                owner: ProcessorOwner::Channel { channel: synth },
                preset,
            },
        );
        assert!(
            matches!(
                result,
                Err(ControlError::Invalid(
                    Invalid::UnknownPreset(_) | Invalid::PresetPath(_)
                ))
            ),
            "{result:?}"
        );
    }
}

#[test]
fn load_preset_reads_a_user_file_into_an_effect_slot() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::new_default();
    let added = run(
        &mut project,
        Command::AddEffect {
            track: MixerTrackIndex(1),
            processor: studio_plugin::builtin::REVERB_ID.into(),
            index: None,
        },
    );
    let Response::EffectAdded { slot } = added else {
        panic!("unexpected {added:?}");
    };
    let mut config = studio_plugin::ProcessorConfig::new(studio_plugin::ProcessorId::new(
        studio_plugin::builtin::REVERB_ID,
    ));
    config.state.params = vec![studio_plugin::ParamValue {
        id: studio_plugin::ParamId(5),
        value: 0.6,
    }];
    let preset = studio_plugin::Preset::new("Mine", config);
    let path = dir.path().join("Mine.ospreset");
    std::fs::write(&path, preset.to_json().unwrap()).unwrap();
    run(
        &mut project,
        Command::LoadPreset {
            owner: ProcessorOwner::Effect { slot },
            preset: PresetSpec::File { path },
        },
    );
    let key = studio_core::ProcessorKey::Effect(slot);
    assert_eq!(project.processor(key), Some(&preset.config));
}

#[test]
fn an_instrument_channel_can_start_from_a_factory_preset() {
    let mut project = Project::new_default();
    let id = "Instruments/Bass Drum/House Punch";
    let added = run(
        &mut project,
        Command::AddInstrumentChannel {
            name: None,
            processor: studio_plugin::builtin::KICK_ID.into(),
            mixer_track: None,
            preset: Some(id.into()),
        },
    );
    let Response::ChannelAdded { channel, .. } = added else {
        panic!("unexpected {added:?}");
    };
    let entry = studio_plugin::find_factory_preset(id).unwrap();
    let expected = studio_plugin::build_factory_preset(entry).unwrap().config;
    assert_eq!(
        project.channel(channel).unwrap().processor(),
        Some(&expected)
    );

    let before = project.channels.clone();
    let result = apply(
        &mut project,
        Command::AddInstrumentChannel {
            name: None,
            processor: studio_plugin::builtin::SYNTH_ID.into(),
            mixer_track: None,
            preset: Some(id.into()),
        },
    );
    assert!(
        matches!(
            result,
            Err(ControlError::Invalid(Invalid::PresetProcessor { .. }))
        ),
        "{result:?}"
    );
    assert_eq!(project.channels, before);
}

#[test]
fn launch_slots_and_performance_mode_are_edits() {
    use crate::model::{
        LaunchContentSpec, LaunchContentView, LaunchModeSpec, LaunchQuantizeSpec, PerformanceView,
    };
    let mut project = Project::new_default();
    let track = project.playlist.tracks[0].id;
    let pattern = project.patterns[0].id;
    let view = |project: &Project| -> Option<PerformanceView> {
        let Response::Snapshot(view) = snapshot(project) else {
            panic!("no snapshot");
        };
        view.performance
    };
    assert_eq!(view(&project), None);
    let set = |scene, content| Command::SetLaunchSlot {
        track,
        scene,
        content,
        mode: Some(LaunchModeSpec::Toggle),
        key: Some(40),
    };
    let loop_pattern = |length| {
        Some(LaunchContentSpec::Pattern {
            pattern,
            length: Some(Tick(length)),
        })
    };
    apply(&mut project, set(1, loop_pattern(192))).unwrap();
    apply(
        &mut project,
        Command::SetPerformanceMode {
            enabled: Some(true),
            quantize: None,
        },
    )
    .unwrap();
    let shown = view(&project).unwrap();
    assert!(shown.enabled);
    assert_eq!(shown.quantize, LaunchQuantizeSpec::Bar);
    assert_eq!(shown.slots.len(), 1);
    assert_eq!(shown.slots[0].mode, LaunchModeSpec::Toggle);
    assert_eq!(shown.slots[0].key, Some(40));
    let length = Some(Tick(192));
    let content = LaunchContentView::Pattern { pattern, length };
    assert_eq!(shown.slots[0].content, content);

    for (bad, expected) in [
        (set(8, loop_pattern(192)), "scenes are 0 to 7"),
        (set(0, loop_pattern(0)), "at least one tick"),
    ] {
        let error = apply(&mut project, bad).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
    apply(&mut project, set(1, None)).unwrap();
    assert!(view(&project).unwrap().slots.is_empty());
}

#[test]
fn an_instrument_channel_forwards_its_notes_to_a_mixer_track() {
    let mut project = Project::new_default();
    let added = run(
        &mut project,
        Command::AddInstrumentChannel {
            name: Some("Melody".into()),
            processor: studio_plugin::builtin::SYNTH_ID.into(),
            mixer_track: None,
            preset: None,
        },
    );
    let Response::ChannelAdded { channel, .. } = added else {
        panic!("unexpected {added:?}");
    };
    let track = MixerTrackIndex(3);
    set(
        &mut project,
        channel,
        ChannelSetting::NoteTarget(Some(track)),
    )
    .unwrap();
    assert_eq!(
        project.channel(channel).unwrap().voice.note_target,
        Some(track)
    );
    let Response::Snapshot(view) = snapshot(&project) else {
        panic!("not a snapshot");
    };
    let shown = view
        .channels
        .iter()
        .find(|item| item.id == channel)
        .unwrap();
    assert_eq!(shown.voice.unwrap().note_target, Some(3));
    set(&mut project, channel, ChannelSetting::NoteTarget(None)).unwrap();
    assert_eq!(project.channel(channel).unwrap().voice.note_target, None);

    let missing = set(
        &mut project,
        channel,
        ChannelSetting::NoteTarget(Some(MixerTrackIndex(99))),
    );
    assert!(
        matches!(missing, Err(ControlError::NotFound { .. })),
        "{missing:?}"
    );
    let sampler = project.channels[0].id;
    let wrong = set(
        &mut project,
        sampler,
        ChannelSetting::NoteTarget(Some(track)),
    );
    assert!(
        matches!(
            wrong,
            Err(ControlError::Invalid(Invalid::NoteTargetNeedsInstrument))
        ),
        "{wrong:?}"
    );
}

#[test]
fn transform_notes_runs_tools_on_filtered_notes_as_one_undo_step() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let pattern = project.patterns[0].id;
    let channel = project.channels[1].id;
    let notes = [(0, 60), (30, 64), (50, 72), (96, 48)]
        .map(|(start, key)| NoteSpec {
            start: Tick(start),
            length: Tick(96),
            key,
            ..Default::default()
        })
        .to_vec();
    run(
        &mut project,
        Command::WriteNotes {
            pattern,
            channel,
            notes,
            mode: WriteMode::Add,
        },
    );
    let lane = |project: &Project| {
        let mut notes: Vec<(u64, u64, u8)> = project
            .pattern(pattern)
            .unwrap()
            .lane(channel)
            .unwrap()
            .notes
            .iter()
            .map(|n| (n.start.0, n.length.0, n.key))
            .collect();
        notes.sort_unstable();
        notes
    };
    let before = lane(&project);
    let transform = |selection, filter, tool| Command::TransformNotes {
        pattern,
        channel,
        selection,
        filter,
        tool,
    };
    // Quantize only the notes from key 62 up.
    let quantize = transform(
        NoteSelection::All,
        NoteFilterSpec {
            keys: Some([62, 127]),
            ..Default::default()
        },
        NoteTool::Quantize {
            grid: Tick(24),
            parts: QuantizePartsSpec::Start,
            strength: 100,
            swing: 0,
        },
    );
    let applied = apply_recorded(&mut project, &mut history, quantize).unwrap();
    assert_eq!(
        applied,
        Response::NotesTransformed {
            changed: 2,
            added: Vec::new(),
            removed: 0
        }
    );
    assert_eq!(
        lane(&project),
        [(0, 96, 60), (24, 96, 64), (48, 96, 72), (96, 96, 48)]
    );
    history.undo(&mut project).unwrap();
    assert_eq!(lane(&project), before);

    // Chop the first note into 3-3-2 steps.
    let chop = transform(
        NoteSelection::Range {
            start: Tick(0),
            end: Tick(1),
        },
        NoteFilterSpec::default(),
        NoteTool::Chop {
            lengths: vec![Tick(36), Tick(36), Tick(24)],
        },
    );
    let Response::NotesTransformed { changed, added, .. } = run(&mut project, chop) else {
        panic!("chop answers with NotesTransformed");
    };
    assert_eq!((changed, added.len()), (1, 2));
    assert_eq!(
        lane(&project)[..3],
        [(0, 36, 60), (30, 96, 64), (36, 36, 60)]
    );

    // Out-of-range settings are refused before anything changes.
    let error = apply(
        &mut project,
        transform(
            NoteSelection::All,
            NoteFilterSpec::default(),
            NoteTool::Arpeggiate {
                step: Tick(24),
                gate: 80,
                direction: NoteDirectionSpec::Up,
                octaves: 9,
            },
        ),
    )
    .unwrap_err();
    assert!(error.to_string().contains("octaves 9"), "{error}");
}

#[test]
fn randomize_processor_moves_params_in_range_as_one_undo_step() {
    let mut project = Project::new_default();
    let mut history = History::default();
    let synth = add_kit_channel(&mut project, studio_plugin::builtin::SYNTH_ID);
    let owner = ProcessorOwner::Channel { channel: synth };
    let before = snapshot(&project);
    let randomize = |seed| Command::RandomizeProcessor {
        owner,
        amount: RandomAmountSpec::Wild,
        seed: Some(seed),
    };
    apply_recorded(&mut project, &mut history, randomize(5)).unwrap();
    assert_eq!(history.undo_len(), 1);
    let config = project.channel(synth).unwrap().processor().unwrap().clone();
    let params = studio_plugin::builtin_params(&config).unwrap();
    assert!(!config.state.params.is_empty());
    for param in &params {
        if let Some(value) = config.state.param(param.id) {
            assert!((param.min..=param.max).contains(&value), "{}", param.name);
            assert!(!studio_plugin::is_level_param(param), "{}", param.name);
        }
    }
    history.undo(&mut project).unwrap();
    assert_eq!(snapshot(&project), before);
    apply(&mut project, randomize(5)).unwrap();
    assert_eq!(project.channel(synth).unwrap().processor(), Some(&config));
}

#[test]
fn randomize_processor_refuses_a_hosted_plugin() {
    let mut project = Project::new_default();
    let hosted = add_kit_channel(&mut project, "au:aumu:dls :appl");
    let result = apply(
        &mut project,
        Command::RandomizeProcessor {
            owner: ProcessorOwner::Channel { channel: hosted },
            amount: RandomAmountSpec::Subtle,
            seed: None,
        },
    );
    assert!(
        matches!(result, Err(ControlError::Invalid(Invalid::NotBuiltin(_)))),
        "{result:?}"
    );
}

#[test]
fn loops_in_bars_time_shift_and_group_renames_are_checked() {
    let mut project = Project::new_default();
    let first = project.channels[0].id;
    let second = project.channels[1].id;
    let set = |project: &mut Project, channel, setting| {
        apply(project, Command::SetChannel { channel, setting })
    };
    set(&mut project, first, ChannelSetting::LoopBars(2)).unwrap();
    assert_eq!(project.channels[0].loop_steps, Some(32));
    set(&mut project, first, ChannelSetting::LoopBeats(3)).unwrap();
    assert_eq!(project.channels[0].loop_steps, Some(12));
    for setting in [
        ChannelSetting::LoopBars(0),
        ChannelSetting::LoopBars(u32::MAX),
        ChannelSetting::LoopBeats(129),
    ] {
        assert!(matches!(
            set(&mut project, first, setting),
            Err(ControlError::Invalid(Invalid::LoopSteps(_)))
        ));
    }
    set(&mut project, first, ChannelSetting::TimeShift(0.25)).unwrap();
    assert_eq!(project.channels[0].voice.time_shift, 0.25);
    assert!(set(&mut project, first, ChannelSetting::TimeShift(1.5)).is_err());

    for channel in [first, second] {
        let group = ChannelSetting::Group(Some("Drums".into()));
        set(&mut project, channel, group).unwrap();
    }
    let rename = |project: &mut Project, group: &str, name: Option<&str>| {
        apply(
            project,
            Command::RenameChannelGroup {
                group: group.to_owned(),
                name: name.map(str::to_owned),
            },
        )
    };
    rename(&mut project, "Drums", Some(" Beats ")).unwrap();
    for channel in &project.channels[..2] {
        assert_eq!(channel.group.as_deref(), Some("Beats"));
    }
    assert!(matches!(
        rename(&mut project, "Drums", Some("x")),
        Err(ControlError::Invalid(Invalid::NoChannelGroup { .. }))
    ));
    assert!(matches!(
        rename(&mut project, "Beats", Some("  ")),
        Err(ControlError::Invalid(Invalid::ChannelGroup))
    ));
    rename(&mut project, "Beats", None).unwrap();
    assert!(
        project
            .channels
            .iter()
            .all(|channel| channel.group.is_none())
    );
}

#[test]
fn plugin_sandbox_is_set_undone_and_refused_for_built_ins() {
    use studio_core::{EffectSlot, ProcessorKey};
    use studio_plugin::{ProcessorConfig, ProcessorId};

    let mut project = Project::new_default();
    let slots = ["clap:com.example.verb", studio_plugin::builtin::DELAY_ID].map(|id| {
        let slot = project.allocate_effect_slot_id();
        let config = ProcessorConfig::new(ProcessorId::new(id));
        project.mixer.tracks[1]
            .effects
            .push(EffectSlot::new(slot, config));
        slot
    });
    let set = |slot| Command::SetPluginSandbox {
        owner: ProcessorOwner::Effect { slot },
        sandbox: Some(true),
    };
    let sandbox = |project: &Project| {
        project
            .processor(ProcessorKey::Effect(slots[0]))
            .unwrap()
            .sandbox
    };
    let applied = apply(&mut project, set(slots[0])).unwrap();
    assert_eq!(sandbox(&project), Some(true));
    studio_core::apply(&mut project, applied.undo.unwrap().inverse).unwrap();
    assert_eq!(sandbox(&project), None);
    let refused = apply(&mut project, set(slots[1])).unwrap_err();
    assert!(matches!(
        refused,
        crate::error::ControlError::Invalid(crate::error::Invalid::NotHosted(_))
    ));
}

#[test]
fn a_sampler_or_grain_instrument_takes_a_new_file() {
    use studio_plugin::builtin::{GRAIN_ID, SAMPLER_ID, sample_file};
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("Snare.wav");
    std::fs::write(&wav, []).unwrap();
    for id in [SAMPLER_ID, GRAIN_ID] {
        let mut project = Project::new_default();
        let channel = add_kit_channel(&mut project, id);
        let set = |project: &mut Project, path: &std::path::Path| {
            let setting = ChannelSetting::Sample(path.to_path_buf());
            apply(project, Command::SetChannel { channel, setting })
        };
        set(&mut project, &wav).unwrap();
        let config = project
            .processor(studio_core::ProcessorKey::Channel(channel))
            .unwrap();
        assert_eq!(sample_file(&config.state.blob).as_ref(), Some(&wav), "{id}");
        assert!(set(&mut project, &dir.path().join("none.wav")).is_err());
    }
    let mut project = Project::new_default();
    let channel = add_kit_channel(&mut project, studio_plugin::builtin::DRUMS_ID);
    let setting = ChannelSetting::Sample(wav);
    assert!(matches!(
        apply(&mut project, Command::SetChannel { channel, setting }),
        Err(ControlError::Invalid(Invalid::NotASampler))
    ));
}
