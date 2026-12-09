//! Playlist drop edit construction.

use gpui::App;
use studio_core::{Clip, ClipSource, Edit, PatternId, PlaylistTrackId, SampleId, Tick};
use studio_state::{AppState, DraggedSample};

use crate::shared::types::{apply_batch, pattern_length};

pub(crate) fn drop_pattern(
    pattern: PatternId,
    track: PlaylistTrackId,
    start: Tick,
    label: &'static str,
    cx: &mut App,
) {
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let Some(source) = store.project().pattern(pattern) else {
            return;
        };
        let length = pattern_length(source, store.project().time_signature);
        let clip = Clip {
            id: store.allocate_clip_id(),
            track,
            start,
            length,
            source: ClipSource::Pattern {
                pattern,
                offset: Tick::ZERO,
            },
            muted: false,
        };
        apply_batch(store, label, vec![Edit::AddClips { clips: vec![clip] }], cx);
    });
}

pub(crate) fn drop_audio(
    sample: SampleId,
    payload: &DraggedSample,
    track: PlaylistTrackId,
    start: Tick,
    label: &'static str,
    cx: &mut App,
) {
    let state = AppState::global(cx);
    let Some(buffer) = state.samples.read(cx).buffer(sample) else {
        return;
    };
    let project = state.project.clone();
    project.update(cx, |store, cx| {
        if store.project().track(track).is_none() {
            return;
        }
        let edit = store.audio_clip_edits(
            sample,
            &payload.path,
            track,
            start,
            buffer.frames,
            buffer.sample_rate,
        );
        if !edit.is_empty() {
            apply_batch(store, label, edit, cx);
        }
    });
}
