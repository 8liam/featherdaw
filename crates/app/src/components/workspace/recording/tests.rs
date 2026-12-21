use std::time::{Duration, Instant};

use gpui::{AppContext as _, TestAppContext};
use studio_core::{ChannelKind, PPQ};

use super::*;

fn take(store: &ProjectStore, snap: Snap, mode: PlayMode) -> Take {
    let project = store.project();
    let pattern = &project.patterns[0];
    Take {
        pattern: pattern.id,
        mode,
        pattern_length: pattern.length_ticks(project.time_signature),
        snap,
        signature: project.time_signature,
        tempo: TempoMap::fixed(project.tempo),
        midi_clock: None,
        position: None,
        notes_enabled: true,
        held: HashMap::new(),
        notes: BTreeMap::new(),
        loop_takes: false,
        input: None,
        printed_to: None,
        input_track: None,
        automation: false,
    }
}

fn position(origin: u64, elapsed: u64) -> RecordingPosition {
    RecordingPosition {
        origin: Tick(origin),
        elapsed: Tick(elapsed),
        started_at: Some(Instant::now()),
    }
}

#[gpui::test]
fn notes_record_with_or_without_quantization_and_undo(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        for (snap, start) in [(Snap::None, 39), (Snap::Step, 48)] {
            let mut take = take(store, snap, PlayMode::Pattern);
            let pattern = take.pattern;
            let key = Source::Typing(60);
            take.sync(position(19, 20));
            take.down(key, channel, 60, 0.7, None);
            take.sync(position(19, 51));
            take.up(key, None);
            let mut edits = Vec::new();
            take.note_edits(store, &mut edits);
            store
                .apply(
                    Edit::Batch {
                        label: EditLabel("Record take".into()),
                        edits,
                    },
                    cx,
                )
                .unwrap();
            let note = store
                .project()
                .pattern(pattern)
                .unwrap()
                .lane(channel)
                .unwrap()
                .notes[0];
            assert_eq!(
                (note.start, note.length, note.key, note.velocity),
                (Tick(start), Tick(31), 60, 0.7)
            );
            store.undo(cx);
            assert!(
                store
                    .project()
                    .pattern(pattern)
                    .unwrap()
                    .lane(channel)
                    .is_none()
            );
        }
    });
}

#[gpui::test]
fn song_take_uses_record_start_and_extends_current_pattern(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Song);
        let pattern = take.pattern;
        let origin = u64::from(PPQ) * 8;
        let source = Source::Midi(super::super::live_input::Pedal(0, 0), 60);
        take.sync(position(origin, 500));
        take.down(source, channel, 60, 1.0, None);
        take.sync(position(origin, 525));
        take.up(source, None);
        let mut edits = Vec::new();
        take.note_edits(store, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let clip = store.project().playlist.clips[0];
        assert_eq!(clip.start, Tick(origin));
        assert_eq!(clip.length, Tick(768));
        assert_eq!(
            clip.source,
            ClipSource::Pattern {
                pattern,
                offset: Tick::ZERO
            }
        );
        store.undo(cx);
        assert!(store.project().playlist.clips.is_empty());
    });
}

#[gpui::test]
fn captured_audio_becomes_a_playlist_clip_and_undo_keeps_the_wav(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let take = crate::audio::input::test_take(dir.path());
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let start = Tick(192);
        let mut edits = Vec::new();
        let tempo = TempoMap::from_project(store.project(), &ProcessorSlots::default());
        audio_edits(store, &take, start, &tempo, None, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let clip = store.project().playlist.clips[0];
        assert_eq!(clip.start, start);
        let ClipSource::Audio {
            channel,
            offset_frames: 0,
            ..
        } = clip.source
        else {
            unreachable!();
        };
        let channel = &store.project().channels[store.project().channel_index(channel).unwrap()];
        let ChannelKind::AudioClip { sample } = channel.kind else {
            unreachable!()
        };
        assert_eq!(store.project().sample(sample).unwrap().path, take.path);
        assert_eq!(hound::WavReader::open(&take.path).unwrap().len(), 2);
        store.undo(cx);
        assert!(store.project().playlist.clips.is_empty());
        assert!(take.path.is_file());
    });
}

#[gpui::test]
fn audio_take_length_integrates_tempo_changes_from_its_start(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("take.wav");
    let sample_rate = 1000;
    let frames = 1000;
    let mut wav = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for _ in 0..frames {
        wav.write_sample(0_i16).unwrap();
    }
    wav.finalize().unwrap();
    let take = AudioTake {
        path,
        sample_rate,
        frames,
    };
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        store
            .apply(Edit::SetTempo { tempo: Bpm(120.0) }, cx)
            .unwrap();
        let start = Tick(192);
        let target = AutomationTarget::Tempo;
        let scale = studio_project::automation_scale(target, None).unwrap();
        let (_, edits) = store.automation_clip_edits(
            target,
            "Tempo".into(),
            scale.to_normalized(180.0) as f32,
            start.saturating_add(Tick(u64::from(PPQ))),
        );
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Automate tempo".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let tempo = TempoMap::from_project(store.project(), &ProcessorSlots::default());
        let mut edits = Vec::new();
        audio_edits(store, &take, start, &tempo, None, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();

        let clip = store
            .project()
            .playlist
            .clips
            .iter()
            .find(|clip| matches!(clip.source, ClipSource::Audio { .. }))
            .unwrap();
        assert_eq!((clip.start, clip.length), (start, Tick(240)));
    });
}

#[gpui::test]
fn recording_across_loop_end_keeps_auto_pattern_length(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let project = store.project();
        let pattern = &project.patterns[0];
        let signature = project.time_signature;
        let pattern_length = pattern.length_ticks(signature);
        let channel = project.channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Pattern);
        let source = Source::Typing(60);
        let position = RecordingPosition {
            origin: Tick(pattern_length.0 - 4),
            elapsed: Tick::ZERO,
            started_at: Some(Instant::now()),
        };
        take.sync(position);
        take.down(source, channel, 60, 1.0, None);
        take.sync(RecordingPosition {
            elapsed: Tick(12),
            ..position
        });
        take.up(source, None);
        let mut edits = Vec::new();
        take.note_edits(store, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();

        let pattern = &store.project().patterns[0];
        assert_eq!(pattern.length_ticks(signature), pattern_length);
        assert_eq!(pattern.lane(channel).unwrap().notes[0].length, Tick(4));
    });
}

#[gpui::test]
fn midi_queued_during_a_ui_stall_keeps_its_start_and_duration(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        store
            .apply(Edit::SetTempo { tempo: Bpm(120.0) }, cx)
            .unwrap();
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Song);
        let source = Source::Midi(super::super::live_input::Pedal(0, 0), 60);
        let started_at = Instant::now();
        take.sync(RecordingPosition {
            origin: Tick(384),
            elapsed: Tick(192),
            started_at: Some(started_at),
        });

        // Both queued events see the same transport position when the UI drains them.
        take.down(
            source,
            channel,
            60,
            1.0,
            Some(started_at - Duration::from_millis(10)),
        );
        assert!(take.held.is_empty());
        take.down(
            source,
            channel,
            60,
            1.0,
            Some(started_at + Duration::from_millis(250)),
        );
        take.up(source, Some(started_at + Duration::from_millis(500)));

        let note = &take.notes[&(0, channel)][0];
        assert_eq!((note.start, note.length), (Tick(48), Tick(48)));
    });
}

#[test]
fn loop_passes_start_at_the_origin_then_at_the_loop_start() {
    let pass = |start, offset, length| LoopPass {
        start: Tick(start),
        offset: Tick(offset),
        length: Tick(length),
    };
    assert_eq!(
        loop_passes(Tick(96), Tick(700), Tick(384)),
        vec![pass(96, 0, 288), pass(0, 288, 384), pass(0, 672, 28)]
    );
    assert_eq!(
        loop_passes(Tick(0), Tick(100), Tick(384)),
        vec![pass(0, 0, 100)]
    );
    assert!(loop_passes(Tick(0), Tick(100), Tick(0)).is_empty());
}

fn record_note(take: &mut Take, channel: ChannelId, key: u8, from: u64, to: u64) {
    let source = Source::Typing(key);
    take.sync(position(0, from));
    take.down(source, channel, key, 0.8, None);
    take.sync(position(0, to));
    take.up(source, None);
}

#[gpui::test]
fn each_loop_pass_becomes_a_take_with_the_last_active(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Pattern);
        take.loop_takes = true;
        let pattern = take.pattern;
        let length = take.pattern_length.0;
        // A note that was there before recording stays in every take.
        store
            .apply(
                Edit::AddNotes {
                    pattern,
                    channel,
                    notes: vec![Note {
                        id: NoteId(99_000),
                        start: Tick(0),
                        length: Tick(12),
                        key: 40,
                        velocity: 0.5,
                        pan: 0.0,
                        muted: false,
                        expr: Default::default(),
                    }],
                },
                cx,
            )
            .unwrap();
        for (pass, key) in [(0, 60), (1, 62), (2, 64)] {
            record_note(
                &mut take,
                channel,
                key,
                pass * length + 24,
                pass * length + 48,
            );
        }
        let mut edits = Vec::new();
        take.note_edits(store, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let keys = |store: &ProjectStore| -> Vec<u8> {
            let lane = store
                .project()
                .pattern(pattern)
                .unwrap()
                .lane(channel)
                .unwrap();
            lane.notes.iter().map(|note| note.key).collect()
        };
        assert_eq!(keys(store), vec![40, 64]);
        let group = store.project().takes[0].clone();
        assert_eq!((group.len(), group.active), (3, 2));
        let TakeSource::Notes { takes, .. } = &group.source else {
            unreachable!()
        };
        assert_eq!(takes[0].lanes[0].notes.len(), 2);
        store
            .apply(
                Edit::SelectTake {
                    group: group.id,
                    take: 0,
                },
                cx,
            )
            .unwrap();
        assert_eq!(keys(store), vec![40, 60]);
        store.undo(cx);
        assert_eq!(keys(store), vec![40, 64]);
    });
}

#[gpui::test]
fn without_loop_takes_passes_merge_into_the_pattern(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Pattern);
        let pattern = take.pattern;
        let length = take.pattern_length.0;
        record_note(&mut take, channel, 60, 24, 48);
        record_note(&mut take, channel, 62, length + 72, length + 96);
        let mut edits = Vec::new();
        take.note_edits(store, &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let lane = store
            .project()
            .pattern(pattern)
            .unwrap()
            .lane(channel)
            .unwrap();
        assert_eq!(lane.notes.len(), 2);
        assert!(store.project().takes.is_empty());
    });
}

#[gpui::test]
fn looped_audio_stacks_one_clip_per_pass(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut take = crate::audio::input::test_take(dir.path());
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let tempo = TempoMap::fixed(store.project().tempo);
        let loop_length = Tick(384);
        let frames_per_tick = frames_per_tick(take.sample_rate, tempo.base);
        // Two and a half loops of audio.
        take.frames = (960.0 * frames_per_tick) as usize + 1;
        let mut edits = Vec::new();
        audio_edits(store, &take, Tick(0), &tempo, Some(loop_length), &mut edits);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let project = store.project();
        let clips = &project.playlist.clips;
        assert_eq!(clips.len(), 3);
        let tracks: BTreeSet<_> = clips.iter().map(|clip| clip.track).collect();
        assert_eq!(tracks.len(), 3);
        let group = &project.takes[0];
        assert_eq!(group.active, 2);
        let TakeSource::Audio { clips: ids } = group.source.clone() else {
            unreachable!()
        };
        let clip = |index: usize| *project.clip(ids[index]).unwrap();
        assert!(clip(0).muted && clip(1).muted && !clip(2).muted);
        assert_eq!(clip(1).length, loop_length);
        assert_eq!(clip(2).length, Tick(192));
        let ClipSource::Audio { offset_frames, .. } = clip(1).source else {
            unreachable!()
        };
        assert_eq!(offset_frames, (384.0 * frames_per_tick).round() as u64);
        let group = group.id;
        store
            .apply(Edit::SelectTake { group, take: 1 }, cx)
            .unwrap();
        let project = store.project();
        let muted: Vec<bool> = ids
            .iter()
            .map(|id| project.clip(*id).unwrap().muted)
            .collect();
        assert_eq!(muted, vec![true, false, true]);
    });
}

#[gpui::test]
fn a_printed_take_plays_past_the_track_it_was_printed_from(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let take = crate::audio::input::test_print(dir.path());
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let mut edits = Vec::new();
        let tempo = TempoMap::from_project(store.project(), &ProcessorSlots::default());
        audio_edits(store, &take, Tick::ZERO, &tempo, None, &mut edits);
        // The armed insert routes to bus 3, so the printed clip goes there.
        route_new_channels(&mut edits, MixerTrackIndex(3));
        store
            .apply(
                Edit::Batch {
                    label: EditLabel("Record take".into()),
                    edits,
                },
                cx,
            )
            .unwrap();
        let clip = store.project().playlist.clips[0];
        let ClipSource::Audio { channel, .. } = clip.source else {
            unreachable!();
        };
        let channel = &store.project().channels[store.project().channel_index(channel).unwrap()];
        assert_eq!(channel.mixer_track, MixerTrackIndex(3));
        assert_eq!(
            hound::WavReader::open(&take.path).unwrap().spec().channels,
            2
        );
    });
}
