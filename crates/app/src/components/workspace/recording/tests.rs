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
        song_loop: None,
        punch: None,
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
            let note = &store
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
fn recorded_expression_plays_back_as_it_was_played(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Pattern);
        let source = |member, key| Source::Midi(super::super::live_input::Pedal(0, member), key);
        let (low, high) = (source(1, 60), source(2, 64));
        take.sync(position(0, 10));
        take.down(low, channel, 60, 0.7, None);
        take.down(high, channel, 64, 0.7, None);
        take.express(high, ExpressionKind::Pressure, 0.25, None);
        // The low note slides up two semitones in 40 ticks, then holds.
        for step in 0..=40 {
            take.sync(position(0, 30 + step));
            take.express(low, ExpressionKind::Bend, step as f32 / 20.0, None);
        }
        take.sync(position(0, 110));
        take.up(low, None);
        take.up(high, None);
        // Nothing holds this note any more.
        take.express(low, ExpressionKind::Bend, 9.0, None);
        let mut edits = Vec::new();
        take.note_edits(store, &mut edits);
        for edit in edits {
            store.apply(edit, cx).unwrap();
        }

        let song = studio_project::compile_song(
            store.project(),
            &SamplePool::new(),
            &ProcessorSlots::default(),
        );
        let played = |key: u8, kind: ExpressionKind, at: f64| {
            let note = song.patterns[0]
                .notes
                .iter()
                .find(|note| note.key == key)
                .unwrap();
            assert_eq!((note.start, note.length), (Tick(10), Tick(100)));
            let curves = &song.curves[note.curve.unwrap() as usize].curves;
            studio_core::curve_value(curves.points(kind), at)
        };
        for (at, bend) in [
            (0.0, 0.0),
            (20.0, 0.0),
            (40.0, 1.0),
            (60.0, 2.0),
            (99.0, 2.0),
        ] {
            let value = played(60, ExpressionKind::Bend, at).unwrap();
            assert!((value - bend).abs() < 0.06, "{value} at {at}, not {bend}");
        }
        assert_eq!(played(60, ExpressionKind::Pressure, 50.0), None);
        assert_eq!(played(64, ExpressionKind::Bend, 50.0), None);
        assert_eq!(played(64, ExpressionKind::Pressure, 50.0), Some(0.25));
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
        audio_edits(
            store,
            &take,
            start,
            &tempo,
            AudioLayout::default(),
            &mut edits,
        );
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
        audio_edits(
            store,
            &take,
            start,
            &tempo,
            AudioLayout::default(),
            &mut edits,
        );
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
    let bar = LoopRegion::between(Tick(0), Tick(384)).unwrap();
    assert_eq!(
        loop_passes(Tick(96), Tick(700), bar),
        vec![pass(96, 0, 288), pass(0, 288, 384), pass(0, 672, 28)]
    );
    assert_eq!(loop_passes(Tick(0), Tick(100), bar), vec![pass(0, 0, 100)]);
    let empty = LoopRegion {
        start: Tick(5),
        end: Tick(5),
    };
    assert!(loop_passes(Tick(0), Tick(100), empty).is_empty());
    // A song selection with a pre-roll before it: the first pass runs from
    // the record start to the selection end.
    let selection = LoopRegion::between(Tick(384), Tick(768)).unwrap();
    assert_eq!(
        loop_passes(Tick(192), Tick(1000), selection),
        vec![pass(192, 0, 576), pass(384, 576, 384), pass(384, 960, 40)]
    );
}

#[test]
fn punch_cuts_passes_to_its_range_and_drops_the_rest() {
    let pass = |start, offset, length| LoopPass {
        start: Tick(start),
        offset: Tick(offset),
        length: Tick(length),
    };
    let passes = vec![pass(192, 0, 576), pass(384, 576, 384)];
    assert_eq!(punch_passes(passes.clone(), None), passes);
    let punch = LoopRegion::between(Tick(480), Tick(600));
    assert_eq!(
        punch_passes(passes, punch),
        vec![pass(480, 288, 120), pass(480, 672, 120)]
    );
    let outside = LoopRegion::between(Tick(0), Tick(100));
    assert!(punch_passes(vec![pass(192, 0, 576)], outside).is_empty());
}

#[test]
fn song_ticks_fold_into_the_selection_pass_by_pass() {
    let selection = LoopRegion::between(Tick(384), Tick(768)).unwrap();
    assert_eq!(fold_song(Tick(500), selection), (0, Tick(500)));
    assert_eq!(fold_song(Tick(768), selection), (1, Tick(384)));
    assert_eq!(fold_song(Tick(768 + 384 + 10), selection), (2, Tick(394)));
}

#[gpui::test]
fn punched_audio_keeps_only_the_punch_range(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut take = crate::audio::input::test_take(dir.path());
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let tempo = TempoMap::fixed(store.project().tempo);
        let frames_per_tick = frames_per_tick(take.sample_rate, tempo.base);
        take.frames = (768.0 * frames_per_tick) as usize + 1;
        let layout = AudioLayout {
            loop_region: None,
            punch: LoopRegion::between(Tick(384 + 96), Tick(384 + 288)),
        };
        let mut edits = Vec::new();
        assert!(audio_edits(store, &take, Tick(384), &tempo, layout, &mut edits).is_some());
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
        assert_eq!(clip.start, Tick(480));
        assert_eq!(clip.length, Tick(192));
        let ClipSource::Audio { offset_frames, .. } = clip.source else {
            unreachable!()
        };
        assert_eq!(offset_frames, (96.0 * frames_per_tick).round() as u64);
        // A take wholly outside the punch adds nothing.
        let layout = AudioLayout {
            loop_region: None,
            punch: LoopRegion::between(Tick(0), Tick(96)),
        };
        let mut edits = Vec::new();
        assert!(audio_edits(store, &take, Tick(384), &tempo, layout, &mut edits).is_none());
        assert!(edits.is_empty());
    });
}

#[gpui::test]
fn song_loop_audio_from_a_pre_roll_stacks_one_take_per_selection_pass(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut take = crate::audio::input::test_take(dir.path());
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let tempo = TempoMap::fixed(store.project().tempo);
        let frames_per_tick = frames_per_tick(take.sample_rate, tempo.base);
        // From one beat of pre-roll, through the selection twice.
        take.frames = ((96 + 384 * 2) as f64 * frames_per_tick) as usize + 1;
        let selection = LoopRegion::between(Tick(384), Tick(768));
        let layout = AudioLayout {
            loop_region: selection,
            punch: selection,
        };
        let mut edits = Vec::new();
        audio_edits(store, &take, Tick(288), &tempo, layout, &mut edits);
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
        let TakeSource::Audio { clips: ids } = project.takes[0].source.clone() else {
            unreachable!()
        };
        assert_eq!(ids.len(), 2, "the pre-roll is punched out");
        for (index, id) in ids.iter().enumerate() {
            let clip = project.clip(*id).unwrap();
            assert_eq!(clip.start, Tick(384));
            assert_eq!(clip.length, Tick(384));
            let ClipSource::Audio { offset_frames, .. } = clip.source else {
                unreachable!()
            };
            let offset = 96 + 384 * index as u64;
            assert_eq!(
                offset_frames,
                (offset as f64 * frames_per_tick).round() as u64
            );
            assert_eq!(clip.muted, index == 0);
        }
    });
}

#[gpui::test]
fn song_loop_notes_fold_into_takes_and_punch_drops_notes_outside(cx: &mut TestAppContext) {
    let project = cx.new(ProjectStore::new);
    project.update(cx, |store, cx| {
        let channel = store.project().channels[0].id;
        let mut take = take(store, Snap::None, PlayMode::Song);
        let selection = LoopRegion::between(Tick(384), Tick(768)).unwrap();
        take.song_loop = Some(selection);
        take.loop_takes = true;
        take.punch = Some(selection);
        let at = |take: &mut Take, elapsed: u64| take.sync(position(288, elapsed));
        let source = Source::Typing(60);
        // In the pre-roll: punched out.
        at(&mut take, 10);
        take.down(source, channel, 60, 0.8, None);
        at(&mut take, 20);
        take.up(source, None);
        // Pass 0, song tick 480.
        at(&mut take, 192);
        take.down(source, channel, 60, 0.8, None);
        at(&mut take, 240);
        take.up(source, None);
        // Pass 1, song tick 400: unwrapped 768 + 16.
        at(&mut take, 784 - 288);
        take.down(source, channel, 62, 0.8, None);
        at(&mut take, 784 - 288 + 24);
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
        let project = store.project();
        let TakeSource::Notes { takes, .. } = &project.takes[0].source else {
            unreachable!()
        };
        assert_eq!(takes.len(), 2);
        // Notes count from the record start, where the clip goes.
        let starts = |take: &NoteTake| -> Vec<(u8, Tick)> {
            take.lanes[0]
                .notes
                .iter()
                .map(|note| (note.key, note.start))
                .collect()
        };
        assert_eq!(starts(&takes[0]), vec![(60, Tick(192))]);
        assert_eq!(starts(&takes[1]), vec![(62, Tick(112))]);
        let lane = project.patterns[0].lane(channel).unwrap();
        assert_eq!(lane.notes.len(), 1, "the last pass is active");
        assert_eq!(lane.notes[0].key, 62);
        assert!(project.playlist.clips.iter().any(
            |clip| clip.start == Tick(288) && matches!(clip.source, ClipSource::Pattern { .. })
        ));
    });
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
        let layout = AudioLayout {
            loop_region: LoopRegion::between(Tick::ZERO, loop_length),
            punch: None,
        };
        audio_edits(store, &take, Tick(0), &tempo, layout, &mut edits);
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
        audio_edits(
            store,
            &take,
            Tick::ZERO,
            &tempo,
            AudioLayout::default(),
            &mut edits,
        );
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
