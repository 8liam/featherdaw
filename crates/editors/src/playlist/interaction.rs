//! Playlist drop edit construction.

use gpui::App;
use studio_core::time::frames_per_tick;
use studio_core::{
    Channel, ChannelKind, Clip, ClipSource, Edit, PatternId, PlaylistTrackId, SampleId, SampleRef,
    Tick,
};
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
        let frame_scale = frames_per_tick(buffer.sample_rate, store.project().tempo);
        if frame_scale <= 0.0 || buffer.frames == 0 {
            return;
        }
        let length = Tick(((buffer.frames as f64 / frame_scale).ceil() as u64).max(1));
        let mut edits = Vec::new();
        if store.project().sample(sample).is_none() {
            edits.push(Edit::AddSample {
                sample: SampleRef {
                    id: sample,
                    path: payload.path.clone(),
                    relative_path: None,
                },
            });
        }
        let index = store.project().channels.len();
        let name = payload.path.file_stem().map_or_else(
            || payload.name.to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let mut channel = Channel::sampler(store.allocate_channel_id(), name);
        channel.kind = ChannelKind::AudioClip { sample };
        let source = ClipSource::Audio {
            channel: channel.id,
            offset_frames: 0,
        };
        let clip = Clip {
            id: store.allocate_clip_id(),
            track,
            start,
            length,
            source,
            muted: false,
        };
        edits.extend([
            Edit::AddChannel { channel, index },
            Edit::AddClips { clips: vec![clip] },
        ]);
        apply_batch(store, label, edits, cx);
    });
}
