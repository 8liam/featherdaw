//! The audio editor against a live project store: background edits, zoom,
//! snapping, saving and recorded takes.

use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use studio_core::{SampleTarget, Tick, target_sample};
use studio_media::edit::{AudioDoc, FrameRange, SAMPLES_DIR, load_audio, save_wav};
use studio_state::AppState;

use super::actions::Action;
use super::config::{MIN_VIEW_FRAMES, RECORD_FAILED};
use super::paint::FineView;
use super::types::AudioEditor;

const RATE: u32 = 48_000;
const FRAMES: usize = 48_000;
/// Samples per cycle of the test wave, so every multiple of half is a zero
/// crossing.
const PERIOD: usize = 100;

fn sine(frames: usize) -> AudioDoc {
    let plane = (0..frames)
        .map(|frame| {
            let phase = frame as f64 / PERIOD as f64 * std::f64::consts::TAU;
            (0.5 * phase.sin()) as f32
        })
        .collect::<Vec<_>>();
    AudioDoc {
        sample_rate: RATE,
        planes: vec![plane.clone(), plane],
    }
}

fn wav(dir: &Path, name: &str, frames: usize) -> PathBuf {
    let path = dir.join(name);
    save_wav(&sine(frames), &path).unwrap();
    path
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

/// An editor with `path` open, asked for as the menus do.
fn open<'a>(
    path: &Path,
    target: Option<SampleTarget>,
    cx: &'a mut TestAppContext,
) -> (Entity<AudioEditor>, &'a mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(AudioEditor::new);
    cx.update(|_, cx| {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |state, cx| {
            state.open_audio_editor(path.to_path_buf(), target, cx);
        });
    });
    cx.run_until_parked();
    (editor, cx)
}

fn act(editor: &Entity<AudioEditor>, action: Action, cx: &mut VisualTestContext) {
    editor.update(cx, |editor, cx| editor.act(action, cx));
    cx.run_until_parked();
}

fn planes(editor: &Entity<AudioEditor>, cx: &mut VisualTestContext) -> Vec<Vec<f32>> {
    editor.read_with(cx, |editor, _| {
        editor.session.as_ref().unwrap().doc().planes.clone()
    })
}

#[gpui::test]
fn edits_run_in_the_background_and_undo_restores_every_sample(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (editor, cx) = open(&wav(dir.path(), "take.wav", FRAMES), None, cx);
    let original = planes(&editor, cx);
    editor.update(cx, |editor, cx| {
        editor.selection = Some(FrameRange::new(100, 1_100));
        editor.act(Action::Cut, cx);
        // The session is with the worker; the old waveform stays up and a
        // second edit is ignored.
        assert!(editor.session.is_none());
        assert_eq!(editor.frames(), FRAMES);
        editor.act(Action::Reverse, cx);
    });
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.frames(), FRAMES - 1_000);
        assert_eq!(editor.peaks.as_ref().unwrap().frames, FRAMES - 1_000);
        assert_eq!((editor.selection, editor.cursor), (None, 100));
    });
    act(&editor, Action::Paste, cx);
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.selection, Some(FrameRange::new(100, 1_100)));
    });
    assert_eq!(planes(&editor, cx), original);
    for _ in 0..2 {
        editor.update(cx, |editor, cx| editor.undo(cx));
        cx.run_until_parked();
    }
    assert_eq!(planes(&editor, cx), original);
}

#[gpui::test]
fn a_file_opened_during_an_edit_wins_and_a_bad_file_keeps_the_open_one(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (editor, cx) = open(&wav(dir.path(), "a.wav", FRAMES), None, cx);
    let other = wav(dir.path(), "b.wav", 5_000);
    editor.update(cx, |editor, cx| {
        editor.act(Action::Reverse, cx);
        editor.load(other, None, cx);
    });
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.frames(), 5_000);
        assert!(!editor.file.as_ref().unwrap().dirty);
    });
    editor.update(cx, |editor, cx| {
        editor.act(Action::Reverse, cx);
        editor.load(dir.path().join("missing.wav"), None, cx);
    });
    cx.run_until_parked();
    editor.read_with(cx, |editor, _| {
        assert_eq!(editor.frames(), 5_000);
        assert!(editor.session.is_some());
        assert!(editor.file.as_ref().unwrap().dirty);
    });
}

#[gpui::test]
fn zoom_fits_the_selection_and_snap_moves_it_to_zero_crossings(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (editor, cx) = open(&wav(dir.path(), "take.wav", FRAMES), None, cx);
    editor.update(cx, |editor, cx| {
        editor.selection = Some(FrameRange::new(1_013, 2_038));
        editor.zoom_selection(cx);
        assert_eq!((editor.view_start, editor.view_frames), (1_013, 1_025));
        editor.snap = false;
        editor.snap_selection();
        assert_eq!(editor.selection, Some(FrameRange::new(1_013, 2_038)));
        editor.snap = true;
        editor.snap_selection();
        let range = editor.selection.unwrap();
        for (edge, crossing) in [(range.start, 1_000), (range.end, 2_050)] {
            assert!(edge.abs_diff(crossing) <= 1, "{range:?}");
        }
        assert_eq!(editor.cursor, range.start);
        // One frame is still a selection, shown in the closest view.
        editor.selection = Some(FrameRange::new(FRAMES - 1, FRAMES));
        editor.zoom_selection(cx);
        assert_eq!(editor.view_frames, MIN_VIEW_FRAMES);
        assert_eq!(editor.view_start, FRAMES - MIN_VIEW_FRAMES);
    });
}

#[gpui::test]
fn saving_to_the_project_repoints_the_clip_and_keeps_the_original(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let source = wav(dir.path(), "take.wav", FRAMES);
    let original = std::fs::read(&source).unwrap();
    let store = cx.update(|cx| AppState::global(cx).project.clone());
    let clip = store
        .update(cx, |store, cx| {
            store.place_audio_file(&source, FRAMES, RATE, Tick::ZERO, "Place", cx)
        })
        .unwrap();
    let target = SampleTarget::Clip(clip);
    let (editor, cx) = open(&source, Some(target), cx);
    act(&editor, Action::Reverse, cx);
    editor.update(cx, |editor, cx| editor.save_to_project(cx));
    cx.run_until_parked();

    let playing = |cx: &mut VisualTestContext| {
        store.read_with(cx, |store, _| {
            target_sample(store.project(), target).unwrap()
        })
    };
    let saved = playing(cx);
    assert_ne!(saved, source);
    assert_eq!(saved.parent().unwrap().file_name().unwrap(), SAMPLES_DIR);
    assert_eq!(std::fs::read(&source).unwrap(), original);
    assert_eq!(load_audio(&saved).unwrap().planes, planes(&editor, cx));
    store.update(cx, |store, cx| store.undo(cx));
    assert_eq!(playing(cx), source);

    // Only picking the original in Save as replaces it.
    editor.update(cx, |editor, cx| editor.write_to(source.clone(), cx));
    cx.run_until_parked();
    assert_eq!(load_audio(&source).unwrap().planes, planes(&editor, cx));
}

#[gpui::test]
fn a_recorded_take_goes_in_at_the_cursor(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let take = wav(dir.path(), "Take 1.wav", 700);
    let (editor, cx) = open(&wav(dir.path(), "song.wav", FRAMES), None, cx);
    editor.update(cx, |editor, cx| {
        editor.recording_started(Ok(()), cx);
        assert!(editor.recording);
        editor.cursor = 500;
        editor.recording_finished(Ok(Some(take.clone())), cx);
        assert!(!editor.recording);
    });
    cx.run_until_parked();
    editor.update(cx, |editor, cx| {
        assert_eq!(editor.frames(), FRAMES + 700);
        assert_eq!(editor.selection, Some(FrameRange::new(500, 1_200)));
        editor.recording_started(Err("no input".into()), cx);
        assert!(!editor.recording);
        assert!(editor.status.starts_with(RECORD_FAILED));
    });

    // With nothing open the take opens by itself.
    let (empty, cx) = cx.add_window_view(AudioEditor::new);
    empty.update(cx, |editor, cx| {
        editor.recording_finished(Ok(Some(take)), cx);
    });
    cx.run_until_parked();
    empty.read_with(cx, |editor, _| assert_eq!(editor.frames(), 700));
}

#[test]
fn the_close_view_follows_the_line_between_samples() {
    let plane = vec![0.0, 1.0, -1.0, 0.5];
    let view = FineView::of(&[plane], 1, 2);
    assert_eq!(view.range(0, 0.0, 0.5), Some((0.0, 1.0)));
    assert_eq!(view.range(0, 0.0, 1.0), Some((-1.0, 1.0)));
    assert_eq!(view.range(0, 1.5, 1.75), Some((-0.25, 0.125)));
    assert_eq!(view.range(0, 9.0, 9.5), None);
}
