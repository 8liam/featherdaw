use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext};
use studio_core::{Edit, EngineCommand, SampleId, SampleRef};

use super::SampleStore;
use crate::app_state::AppState;
use crate::engine_bridge::bridge::tests::setup;
use crate::sample_store::config::{PREVIEW_CACHE_SIZE, PREVIEW_HEAD_SECONDS, PREVIEW_SECONDS};
use crate::types::ProjectEvent;

const RATE: u32 = 48_000;

fn write_wav(path: &Path, frames: u32) -> PathBuf {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..frames {
        writer.write_sample((frame % 100) as i16 * 100).unwrap();
    }
    writer.finalize().unwrap();
    path.to_owned()
}

fn store(cx: &mut TestAppContext) -> Entity<SampleStore> {
    cx.update(|cx| AppState::global(cx).samples.clone())
}

#[gpui::test]
async fn loading_twice_gives_one_sample(cx: &mut TestAppContext) {
    setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir.path().join("kick.wav"), 1_000);
    let indirect = dir.path().join(".").join("kick.wav");
    let store = store(cx);

    let first = store.update(cx, |store, cx| store.load(path.clone(), cx));
    let second = store.update(cx, |store, cx| store.load(indirect, cx));
    let first = first.await.unwrap();
    assert_eq!(second.await.unwrap(), first);
    store.read_with(cx, |store, _| {
        assert_eq!(store.pool().len(), 1);
        assert_eq!(store.buffer(first).unwrap().frames, 1_000);
        assert_eq!(store.peaks(first).unwrap().frames, 1_000);
    });
}

#[gpui::test]
async fn a_missing_file_is_an_error(cx: &mut TestAppContext) {
    setup(cx);
    let task = store(cx).update(cx, |store, cx| store.load("/no/such/file.wav".into(), cx));
    assert!(task.await.is_err());
}

#[gpui::test]
fn previews_are_sent_and_cached(cx: &mut TestAppContext) {
    let log = setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let store = store(cx);
    let paths: Vec<PathBuf> = (0..=PREVIEW_CACHE_SIZE)
        .map(|index| write_wav(&dir.path().join(format!("{index}.wav")), 100))
        .collect();
    for path in &paths {
        store.update(cx, |store, cx| store.preview(path.clone(), false, cx));
        cx.run_until_parked();
    }
    store.read_with(cx, |store, _| {
        assert_eq!(store.previews.len(), PREVIEW_CACHE_SIZE);
        assert!(store.previews.iter().all(|(path, _)| *path != paths[0]));
    });

    // A cached file plays at once, even if it has gone from disk.
    std::fs::remove_file(&paths[1]).unwrap();
    log.borrow_mut().commands.clear();
    store.update(cx, |store, cx| store.preview(paths[1].clone(), true, cx));
    store.update(cx, |store, cx| store.preview(paths[2].clone(), false, cx));
    let lengths: Vec<Option<usize>> = log
        .borrow()
        .commands
        .iter()
        .filter_map(|command| match command {
            EngineCommand::Preview(request) => Some(request.max_frames),
            _ => None,
        })
        .collect();
    assert_eq!(
        lengths,
        [None, Some(RATE as usize * PREVIEW_SECONDS as usize)]
    );
}

/// Frames of the buffer and most frames to play of each preview sent.
fn previews_sent(
    log: &std::cell::RefCell<crate::engine_bridge::bridge::tests::Log>,
) -> Vec<(usize, Option<usize>)> {
    log.borrow()
        .commands
        .iter()
        .filter_map(|command| match command {
            EngineCommand::Preview(request) => Some((request.buffer.frames, request.max_frames)),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn a_long_file_plays_from_its_head_once(cx: &mut TestAppContext) {
    let log = setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir.path().join("long.wav"), 10 * RATE);
    let store = store(cx);
    let short = Some((RATE * PREVIEW_SECONDS) as usize);
    let whole = 10 * RATE as usize;
    store.update(cx, |store, cx| store.preview(path.clone(), false, cx));
    cx.run_until_parked();
    let head = (RATE * PREVIEW_HEAD_SECONDS) as usize;
    assert_eq!(previews_sent(&log), [(head, short)]);

    // The whole file is kept for its waveform and the next audition.
    store.read_with(cx, |store, _| {
        assert_eq!(store.preview_peaks(&path).unwrap().frames, whole);
    });
    store.update(cx, |store, cx| store.preview(path.clone(), true, cx));
    store.update(cx, |store, cx| store.preview(path, false, cx));
    assert_eq!(
        previews_sent(&log),
        [(head, short), (whole, None), (whole, short)]
    );
}

#[gpui::test]
fn only_the_latest_preview_request_plays(cx: &mut TestAppContext) {
    let log = setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let first = write_wav(&dir.path().join("a.wav"), 100);
    let second = write_wav(&dir.path().join("b.wav"), 200);
    let store = store(cx);
    store.update(cx, |store, cx| {
        store.preview(first, false, cx);
        store.preview(second, false, cx);
    });
    cx.run_until_parked();
    let frames: Vec<usize> = log
        .borrow()
        .commands
        .iter()
        .filter_map(|command| match command {
            EngineCommand::Preview(request) => Some(request.buffer.frames),
            _ => None,
        })
        .collect();
    assert_eq!(frames, [200]);
}

#[gpui::test]
fn opening_a_project_loads_its_samples_under_their_ids(cx: &mut TestAppContext) {
    setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir.path().join("saved.wav"), 300);
    let id = SampleId(9_000);
    let project = cx.update(|cx| AppState::global(cx).project.clone());
    project.update(cx, |project, cx| {
        let sample = SampleRef {
            id,
            path,
            relative_path: None,
        };
        project.apply(Edit::AddSample { sample }, cx).unwrap();
        cx.emit(ProjectEvent::Loaded);
    });
    cx.run_until_parked();
    store(cx).read_with(cx, |store, _| {
        assert_eq!(store.buffer(id).unwrap().frames, 300);
    });
}

#[gpui::test]
fn a_sample_added_by_an_edit_is_loaded(cx: &mut TestAppContext) {
    setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir.path().join("edited.wav"), 400);
    let id = SampleId(9_001);
    let project = cx.update(|cx| AppState::global(cx).project.clone());
    // No `load` first, as over the control socket.
    project.update(cx, |project, cx| {
        let sample = SampleRef {
            id,
            path,
            relative_path: None,
        };
        project.apply(Edit::AddSample { sample }, cx).unwrap();
    });
    cx.run_until_parked();
    store(cx).read_with(cx, |store, _| {
        assert_eq!(store.buffer(id).unwrap().frames, 400);
    });
}

#[test]
fn slices_keep_each_channel_and_stop_at_the_end() {
    let buffer = studio_core::SampleBuffer {
        sample_rate: 48_000,
        channels: 2,
        frames: 4,
        data: vec![0.0, 1.0, 2.0, 3.0, 10.0, 11.0, 12.0, 13.0].into(),
    };
    let cut = super::slice(&buffer, 1, 10).expect("in range");
    assert_eq!(cut.frames, 3);
    assert_eq!(&*cut.data, &[1.0, 2.0, 3.0, 11.0, 12.0, 13.0]);
    assert!(super::slice(&buffer, 4, 2).is_none());
}

#[gpui::test]
async fn a_rate_change_decodes_loaded_samples_again(cx: &mut TestAppContext) {
    const NEW_RATE: u32 = 24_000;
    setup(cx);
    let dir = tempfile::tempdir().unwrap();
    let path = write_wav(&dir.path().join("kick.wav"), 4_800);
    let gone = write_wav(&dir.path().join("gone.wav"), 4_800);
    let store = store(cx);
    let id = store.update(cx, |store, cx| store.load(path, cx)).await;
    let id = id.unwrap();
    let lost = store.update(cx, |store, cx| store.load(gone.clone(), cx));
    let lost = lost.await.unwrap();
    std::fs::remove_file(&gone).unwrap();

    cx.update(|cx| {
        AppState::global(cx)
            .engine
            .clone()
            .update(cx, |engine, _| engine.set_sample_rate(NEW_RATE));
    });
    store.update(cx, |store, cx| store.redecode(cx));
    cx.run_until_parked();
    store.read_with(cx, |store, _| {
        let buffer = store.buffer(id).unwrap();
        assert_eq!(buffer.sample_rate, NEW_RATE);
        assert!(buffer.frames.abs_diff(2_400) <= 1, "{}", buffer.frames);
        // A file that is gone keeps playing from the old buffer.
        assert_eq!(store.buffer(lost).unwrap().sample_rate, RATE);
    });
}
