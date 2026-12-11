#![allow(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test"
)]

use gpui::TestAppContext;
use studio_control::{Applied, Command, PatternClipSpec, Response, TailSpec, apply};
use studio_core::Tick;
use studio_state::AppState;

use super::consolidate;

const START: Tick = Tick(384);

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init_demo(cx);
    });
}

#[gpui::test]
async fn consolidate_swaps_the_clip_for_audio_in_one_undo_step(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let (clip, track, before) = cx.update(|cx| {
        let store = AppState::global(cx).project.clone();
        store.update(cx, |store, cx| {
            let project = store.project();
            let command = Command::PlacePatternClips {
                clips: vec![PatternClipSpec {
                    track: project.playlist.tracks[0].id,
                    pattern: project.patterns[0].id,
                    start: START,
                    length: None,
                }],
            };
            let placed = store
                .apply_with(
                    |project| {
                        let Applied { response, undo } = apply(project, command)?;
                        Ok::<_, studio_control::ControlError>((
                            response,
                            undo.map(|undo| (undo.label, undo.inverse)),
                        ))
                    },
                    cx,
                )
                .unwrap();
            let Response::ClipsPlaced { clips } = placed else {
                panic!("not placed: {placed:?}");
            };
            let project = store.project();
            (
                clips[0],
                project.playlist.tracks[0].id,
                project.playlist.clips.clone(),
            )
        })
    });
    let task =
        cx.update(|cx| consolidate(vec![clip], dir.path().join("Rendered"), TailSpec::Cut, cx));
    let response = task.await.expect("consolidate");
    let Response::Consolidated {
        path,
        clip: audio,
        track: placed_on,
        start,
        replaced,
        ..
    } = response
    else {
        panic!("not consolidated: {response:?}");
    };
    assert!(path.is_file());
    assert_eq!((start, placed_on, replaced), (START, track, vec![clip]));
    cx.update(|cx| {
        let store = AppState::global(cx).project.clone();
        let clips = &store.read(cx).project().playlist.clips;
        assert!(clips.iter().any(|c| c.id == audio && c.start == START));
        assert!(clips.iter().all(|c| c.id != clip));
        store.update(cx, |store, cx| store.undo(cx));
        assert_eq!(store.read(cx).project().playlist.clips, before);
    });
}
