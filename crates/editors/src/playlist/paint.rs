//! Clip surface, miniature notes and sample waveform.

use gpui::{App, Bounds, ContentMask, Hsla, Pixels, SharedString, Window, point, px, size};
use studio_core::time::frames_per_tick;
use studio_core::{Clip, ClipSource, Pattern, Project, SampleId, Tick, WaveformPeaks};
use studio_ui::{Theme, ThemeColors, Waveform};

use crate::shared::types::quad;

const INSET: f32 = 4.0;
const CAPTION_HEIGHT: f32 = 15.0;
const MINI_NOTE_HEIGHT: f32 = 1.0;
const MAX_MINI_NOTES: usize = 512;
const WAVEFORM_ALPHA: f32 = 0.66;
const MUTED_ALPHA: f32 = 0.52;
const OVERVIEW_ALPHA: f32 = 0.76;

pub(crate) fn title_color(
    clip: Clip,
    project: &Project,
    colors: ThemeColors,
) -> (Option<SharedString>, Hsla, Option<SampleId>) {
    match clip.source {
        ClipSource::Pattern { pattern, .. } => {
            project
                .pattern(pattern)
                .map_or((None, colors.clip_pattern, None), |pattern| {
                    (
                        Some(pattern.name.clone().into()),
                        Theme::project_color(pattern.color),
                        None,
                    )
                })
        }
        ClipSource::Audio { channel, .. } => {
            project
                .channel(channel)
                .map_or((None, colors.clip_audio, None), |channel| {
                    let sample = match channel.kind {
                        studio_core::ChannelKind::AudioClip { sample } => Some(sample),
                        _ => None,
                    };
                    (
                        Some(channel.name.clone().into()),
                        Theme::project_color(channel.color),
                        sample,
                    )
                })
        }
    }
}

pub(crate) fn face(color: Hsla, muted: bool, selected: bool, colors: ThemeColors) -> Hsla {
    let color = if selected {
        colors.note_selected
    } else {
        color
    };
    let opacity = if muted { MUTED_ALPHA } else { OVERVIEW_ALPHA };
    color.opacity(opacity)
}

pub(crate) fn body(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let inset = px(INSET);
    Bounds::new(
        bounds.origin + point(inset, px(CAPTION_HEIGHT)),
        size(
            (bounds.size.width - inset * 2.0).max(px(0.0)),
            (bounds.size.height - px(CAPTION_HEIGHT) - inset).max(px(0.0)),
        ),
    )
}

pub(crate) fn miniature(
    pattern: &Pattern,
    offset: Tick,
    length: Tick,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if length == Tick::ZERO || body.size.width <= px(0.0) || body.size.height <= px(0.0) {
        return;
    }
    let scale = f64::from(f32::from(body.size.width)) / length.0 as f64;
    let left = offset.saturating_add(Tick(
        (f64::from(f32::from(visible.left() - body.left())) / scale) as u64,
    ));
    let right = offset.saturating_add(Tick(
        (f64::from(f32::from(visible.right() - body.left())) / scale).ceil() as u64,
    ));
    let mut count = 0;
    window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
        for lane in &pattern.lanes {
            let end = lane.notes.partition_point(|note| note.start < right);
            for note in lane.notes[..end]
                .iter()
                .filter(|note| !note.muted && note.start.saturating_add(note.length) > left)
            {
                let start = note.start.max(left);
                let end = note.start.saturating_add(note.length).min(right);
                let x = body.left() + px(((start.0 - offset.0) as f64 * scale) as f32);
                let y = body.top()
                    + (body.size.height - px(MINI_NOTE_HEIGHT)).max(px(0.0))
                        * (1.0 - f32::from(note.key.min(127)) / 127.0);
                let width = px(((end.0 - start.0) as f64 * scale) as f32).max(px(MINI_NOTE_HEIGHT));
                quad(
                    window,
                    Bounds::new(point(x, y), size(width, px(MINI_NOTE_HEIGHT))),
                    color,
                );
                count += 1;
                if count == MAX_MINI_NOTES {
                    return;
                }
            }
        }
    });
}

pub(crate) fn waveform(
    clip: Clip,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    peaks: &WaveformPeaks,
    color: Hsla,
    window: &mut Window,
    cx: &App,
) {
    let ClipSource::Audio { offset_frames, .. } = clip.source else {
        return;
    };
    if body.size.width <= px(0.0) || body.size.height <= px(0.0) {
        return;
    }
    let state = studio_state::AppState::global(cx);
    let frame_scale = frames_per_tick(
        state.engine.read(cx).sample_rate(),
        state.project.read(cx).project().tempo,
    );
    let length = clip.length.0 as f64 * frame_scale;
    let start_ratio = f64::from((visible.left() - body.left()) / body.size.width);
    let end_ratio = f64::from((visible.right() - body.left()) / body.size.width);
    let start = offset_frames.saturating_add((length * start_ratio).floor() as u64);
    let end = offset_frames.saturating_add((length * end_ratio).ceil() as u64);
    let range_end = (end as usize).min(peaks.frames);
    if range_end > start as usize && end > start {
        let drawn_width =
            visible.size.width * ((range_end as u64 - start) as f64 / (end - start) as f64) as f32;
        let bounds = Bounds::new(visible.origin, size(drawn_width, visible.size.height));
        Waveform::paint(
            peaks,
            start as usize..range_end,
            bounds,
            color.opacity(WAVEFORM_ALPHA),
            window,
        );
    }
}
