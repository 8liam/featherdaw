//! Clip surface, miniature notes and sample waveform.

use gpui::{
    App, Bounds, ContentMask, Hsla, PathBuilder, Pixels, SharedString, Window, fill, point, px,
    size,
};
use studio_core::time::frames_per_tick;
use studio_core::{
    AutomationPoint, Clip, ClipSource, Note, Pattern, Project, SampleId, Tick, WaveformPeaks,
    value_at,
};
use studio_ui::{Theme, ThemeColors, Waveform};

use super::config::*;
use crate::shared::types::quad;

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
        ClipSource::Automation { automation, .. } => {
            project
                .automation(automation)
                .map_or((None, colors.clip_pattern, None), |automation| {
                    (
                        Some(automation.name.clone().into()),
                        Theme::project_color(automation.color),
                        None,
                    )
                })
        }
    }
}

/// Draws an automation envelope as a line across the clip body: the top of
/// the body is 1.0 and the bottom 0.0.
pub(crate) fn envelope(
    points: &[AutomationPoint],
    offset: Tick,
    length: Tick,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if points.is_empty() || length == Tick::ZERO || visible.size.width <= px(0.0) {
        return;
    }
    let width = f32::from(body.size.width);
    if width <= 0.0 || body.size.height <= px(0.0) {
        return;
    }
    let ticks_per_pixel = length.0 as f64 / f64::from(width);
    let first = f32::from(visible.left() - body.left()).max(0.0);
    let last = f32::from(visible.right() - body.left()).min(width);
    let mut path = PathBuilder::stroke(px(ENVELOPE_WIDTH));
    let mut x = first;
    let mut started = false;
    while x <= last {
        let tick = offset.0 as f64 + f64::from(x) * ticks_per_pixel;
        let value = value_at(points, tick).unwrap_or(0.0);
        let at = point(
            body.left() + px(x),
            body.bottom() - body.size.height * value,
        );
        if started {
            path.line_to(at);
        } else {
            path.move_to(at);
            started = true;
        }
        if x == last {
            break;
        }
        x = (x + ENVELOPE_STEP).min(last);
    }
    window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    });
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

/// Paints the clip face with an outline and a darker caption strip.
pub(crate) fn surface(
    bounds: Bounds<Pixels>,
    face: Hsla,
    colors: ThemeColors,
    window: &mut Window,
) {
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }
    window.paint_quad(
        fill(bounds, face)
            .border_widths(px(CLIP_EDGE))
            .border_color(colors.border.opacity(CLIP_EDGE_ALPHA)),
    );
    let caption = Bounds::new(
        bounds.origin,
        size(
            bounds.size.width,
            bounds.size.height.min(px(CAPTION_HEIGHT)),
        ),
    );
    quad(window, caption, colors.border.opacity(CAPTION_SHADE_ALPHA));
}

/// Color for the notes and waveform drawn inside a clip.
pub(crate) fn ink(muted: bool, colors: ThemeColors) -> Hsla {
    let opacity = if muted { MUTED_INK_ALPHA } else { INK_ALPHA };
    colors.clip_ink.opacity(opacity)
}

pub(crate) fn body(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let inset = px(CLIP_INSET);
    Bounds::new(
        bounds.origin + point(inset, px(CAPTION_HEIGHT)),
        size(
            (bounds.size.width - inset * 2.0).max(px(0.0)),
            (bounds.size.height - px(CAPTION_HEIGHT) - inset).max(px(0.0)),
        ),
    )
}

fn audible(note: &&Note) -> bool {
    !note.muted
}

/// Draws the pattern's notes with one band per channel lane. Inside a band,
/// notes spread over the lane's own key range, so a drum lane on one key
/// draws a centered line and a melody keeps its shape.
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
    let bands = pattern
        .lanes
        .iter()
        .filter(|lane| lane.notes.iter().any(|note| !note.muted))
        .count();
    if bands == 0 {
        return;
    }
    let band_height = body.size.height / bands as f32;
    let scale = f64::from(f32::from(body.size.width)) / length.0 as f64;
    let left = offset.saturating_add(Tick(
        (f64::from(f32::from(visible.left() - body.left())) / scale) as u64,
    ));
    let right = offset.saturating_add(Tick(
        (f64::from(f32::from(visible.right() - body.left())) / scale).ceil() as u64,
    ));
    let mut count = 0;
    window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
        let lanes = pattern
            .lanes
            .iter()
            .filter(|lane| lane.notes.iter().any(|note| !note.muted));
        for (band, lane) in lanes.enumerate() {
            let (low, high) = lane
                .notes
                .iter()
                .filter(audible)
                .fold((u8::MAX, u8::MIN), |(low, high), note| {
                    (low.min(note.key), high.max(note.key))
                });
            let span = f32::from(high.saturating_sub(low));
            let top = body.top() + band_height * band as f32;
            let note_height = (band_height / (span + 1.0))
                .clamp(px(MINI_NOTE_MIN_HEIGHT), px(MINI_NOTE_MAX_HEIGHT))
                .min(band_height);
            let room = band_height - note_height;
            let end = lane.notes.partition_point(|note| note.start < right);
            for note in lane.notes[..end]
                .iter()
                .filter(audible)
                .filter(|note| note.start.saturating_add(note.length) > left)
            {
                let start = note.start.max(left);
                let end = note.start.saturating_add(note.length).min(right);
                let x = body.left() + px(((start.0 - offset.0) as f64 * scale) as f32);
                let level = if span == 0.0 {
                    0.5
                } else {
                    1.0 - f32::from(note.key - low) / span
                };
                let y = top + room * level;
                let width = px(((end.0 - start.0) as f64 * scale) as f32).max(note_height);
                quad(
                    window,
                    Bounds::new(point(x, y), size(width, note_height)),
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
        Waveform::paint(peaks, start as usize..range_end, bounds, color, window);
    }
}
