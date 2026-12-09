use std::time::Instant;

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
        position: None,
        notes_enabled: true,
        held: HashMap::new(),
        notes: BTreeMap::new(),
        input: None,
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
            take.down(key, channel, 60, 0.7);
            take.sync(position(19, 51));
            take.up(key);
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
        take.down(source, channel, 60, 1.0);
        take.sync(position(origin, 525));
        take.up(source);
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
        audio_edits(store, &take, start, &mut edits);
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
        take.down(source, channel, 60, 1.0);
        take.sync(RecordingPosition {
            elapsed: Tick(12),
            ..position
        });
        take.up(source);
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
