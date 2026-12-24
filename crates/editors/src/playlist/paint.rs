//! Clip surface, miniature notes and sample waveform.

use gpui::{
    BorderStyle, Bounds, ContentMask, Corners, Edges, Hsla, PathBuilder, Pixels, SharedString,
    Window, fill, outline, point, px, size,
};
use std::sync::Arc;

use studio_core::{Automation, Clip, ClipSource, Project, SampleId, Tick, WaveformPeaks, value_at};
use studio_ui::{FlIcon, Theme, ThemeColors, Waveform};

use super::cache::{ClipCache, EnvelopeShape, WaveColumns, WaveLook, wave_columns as measured};
use super::config::*;
use super::preview::PatternPreview;
use crate::shared::config::LINE;
use crate::shared::types::quad;

pub(crate) fn title_color(
    clip: Clip,
    project: &Project,
    preview: Option<&PatternPreview>,
    cache: &ClipCache,
    colors: ThemeColors,
) -> (Option<SharedString>, Hsla, Option<SampleId>) {
    match clip.source {
        ClipSource::Pattern { .. } => preview
            .map_or((None, colors.clip_pattern, None), |preview| {
                (Some(preview.title.clone()), preview.color, None)
            }),
        ClipSource::Audio { channel, .. } => {
            project
                .channel(channel)
                .map_or((None, colors.clip_audio, None), |channel| {
                    let sample = match channel.kind {
                        studio_core::ChannelKind::AudioClip { sample } => Some(sample),
                        _ => None,
                    };
                    (
                        Some(cache.channel_title(channel.id, &channel.name)),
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
                        Some(cache.automation_title(automation.id, &automation.name)),
                        Theme::project_color(automation.color),
                        None,
                    )
                })
        }
    }
}

/// Draws an automation envelope as a line across the clip body: the top of
/// the body is 1.0 and the bottom 0.0. The line comes from `cache` unless
/// the clip is too wide to sample whole.
pub(crate) fn envelope(
    clip: Clip,
    automation: &Automation,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    cache: &ClipCache,
    window: &mut Window,
) {
    let ClipSource::Automation { offset, .. } = clip.source else {
        return;
    };
    let (points, length) = (automation.points.as_slice(), clip.length);
    if points.is_empty() || length == Tick::ZERO || visible.size.width <= px(0.0) {
        return;
    }
    let width = f32::from(body.size.width);
    if width <= 0.0 || body.size.height <= px(0.0) {
        return;
    }
    let shape = EnvelopeShape {
        automation: automation.id,
        offset,
        length,
        width: width.to_bits(),
    };
    if let Some(path) = cache.envelope(clip.id, shape, points, body, visible) {
        window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
            window.paint_path(path, color);
        });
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
    let caption = if selected {
        colors.note_selected
    } else {
        Hsla {
            l: color.l.max(CAPTION_LIGHTNESS),
            ..color
        }
    };
    if muted {
        caption.opacity(MUTED_ALPHA)
    } else {
        caption
    }
}

/// Paints the clip face with a tinted body and a solid caption strip.
pub(crate) fn surface(
    mut bounds: Bounds<Pixels>,
    face: Hsla,
    colors: ThemeColors,
    window: &mut Window,
) {
    if bounds.size.width <= px(0.0) || bounds.size.height <= px(0.0) {
        return;
    }
    bounds.size.width = (bounds.size.width - px(CLIP_SEAM)).max(px(LINE));
    let body = colors.background.blend(face.opacity(OVERVIEW_ALPHA));
    // A larger radius than half a side would draw outside a narrow clip.
    let corner = px(CLIP_CORNER)
        .min(bounds.size.width / 2.0)
        .min(bounds.size.height / 2.0);
    window.paint_quad(fill(bounds, body).corner_radii(corner));
    let caption = Bounds::new(
        bounds.origin,
        size(
            bounds.size.width,
            bounds.size.height.min(px(CAPTION_HEIGHT)),
        ),
    );
    window.paint_quad(fill(caption, face).corner_radii(Corners {
        top_left: corner,
        top_right: corner,
        ..Corners::default()
    }));
}

/// Paints the icon of the clip's type at the left of its caption, on clips
/// wide enough to open their menu from it.
pub(crate) fn type_icon(
    source: ClipSource,
    bounds: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    if bounds.size.width < px(CLIP_MENU_MIN_WIDTH) {
        return;
    }
    let side = px(CLIP_ICON_SIZE);
    let top = (px(CAPTION_HEIGHT) - side) / 2.0;
    let icon = Bounds::new(
        bounds.origin + point(px(CLIP_ICON_INSET), top),
        size(side, side),
    );
    if !icon.intersects(&visible) {
        return;
    }
    match source {
        ClipSource::Pattern { .. } => pattern_icon(icon, color, window),
        ClipSource::Audio { .. } => FlIcon::Sample.paint(icon, color, window),
        ClipSource::Automation { .. } => FlIcon::GraphEditor.paint(icon, color, window),
    }
}

/// `FlIcon::PatternClip` out of quads. Most clips are patterns, and the
/// glyph's paths would take most of the time a playlist repaint has.
fn pattern_icon(icon: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let scale = icon.size.width / PATTERN_ICON_GRID;
    let part = |[left, top, right, bottom]: [f32; 4]| {
        Bounds::from_corners(
            icon.origin + point(scale * left, scale * top),
            icon.origin + point(scale * right, scale * bottom),
        )
    };
    let border = Edges {
        top: scale * PATTERN_ICON_BAR,
        ..Edges::all(px(LINE))
    };
    window.paint_quad(
        outline(part(PATTERN_ICON_FRAME), color, BorderStyle::Solid).border_widths(border),
    );
    for step in PATTERN_ICON_STEPS {
        quad(window, part(step), color);
    }
}

/// Where a clip's name goes: right of its icon, or at the left edge of the
/// `visible` part when the icon is scrolled away.
pub(crate) fn title_bounds(
    source: ClipSource,
    bounds: Bounds<Pixels>,
    visible: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let start = if bounds.size.width < px(CLIP_MENU_MIN_WIDTH) {
        CLIP_ICON_INSET
    } else if matches!(source, ClipSource::Audio { .. }) {
        // The fade in handle sits between the icon and the name.
        CLIP_ICON_ZONE + FADE_HANDLE_SIZE + FADE_HANDLE_SLOP
    } else {
        CLIP_ICON_ZONE
    };
    let left = (bounds.left() + px(start)).max(visible.left() + px(CLIP_ICON_INSET));
    let right = visible.right() - px(CLIP_SEAM);
    Bounds::new(
        point(left, visible.top()),
        size(
            (right - left).max(px(0.0)),
            visible.size.height.min(px(CAPTION_HEIGHT)),
        ),
    )
}

/// Color for the name drawn on a clip with this `face`,
/// readable whatever the project color under it.
pub(crate) fn ink(face: Hsla, muted: bool, colors: ThemeColors) -> Hsla {
    let opacity = if muted { MUTED_INK_ALPHA } else { INK_ALPHA };
    colors
        .ink_on(colors.background.blend(face))
        .opacity(opacity)
}

pub(crate) fn overview_ink(muted: bool, colors: ThemeColors) -> Hsla {
    colors
        .text
        .opacity(if muted { MUTED_INK_ALPHA } else { INK_ALPHA })
}

pub(crate) fn body(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let inset = px(CLIP_INSET);
    Bounds::new(
        bounds.origin + point(inset, px(CAPTION_HEIGHT + CLIP_BODY_GAP)),
        size(
            (bounds.size.width - inset * 2.0).max(px(0.0)),
            (bounds.size.height - px(CAPTION_HEIGHT + CLIP_BODY_GAP) - inset).max(px(0.0)),
        ),
    )
}

/// Draws the pattern's notes with one band per channel lane. Inside a band,
/// notes spread over the lane's own key range, so a drum lane on one key
/// draws a centered line and a melody keeps its shape. A clip longer than
/// its pattern shows the pattern repeated.
pub(crate) fn miniature(
    preview: &PatternPreview,
    offset: Tick,
    length: Tick,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let bands = preview.lanes.len();
    if length == Tick::ZERO
        || bands == 0
        || body.size.width <= px(0.0)
        || body.size.height <= px(0.0)
        || visible.size.width <= px(0.0)
    {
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
        for (band, lane) in preview.lanes.iter().enumerate() {
            let span = lane.span;
            let top = body.top() + band_height * band as f32;
            let thinnest = px(MINI_NOTE_MIN_HEIGHT)
                .min(band_height * MINI_NOTE_MIN_SHARE)
                .max(px(LINE));
            let note_height = (band_height / (span + 1.0))
                .clamp(thinnest, px(MINI_NOTE_MAX_HEIGHT))
                .min(band_height);
            let room = band_height - note_height;
            // Notes on one level that touch on screen merge into one quad.
            let mut run: Option<Bounds<Pixels>> = None;
            for note in preview.looped(lane, left, right) {
                let start = note.start.max(left);
                let end = note.end.min(right);
                let x = body.left() + px(((start.0 - offset.0) as f64 * scale) as f32);
                let y = top + room * note.level;
                let width =
                    px(((end.0 - start.0) as f64 * scale) as f32).max(px(MINI_NOTE_MIN_WIDTH));
                let bounds = Bounds::new(point(x, y), size(width, note_height));
                if let Some(current) = &mut run
                    && current.origin.y == y
                    && x <= current.right() + px(MINI_MERGE_GAP)
                {
                    current.size.width = current.size.width.max(bounds.right() - current.left());
                    continue;
                }
                if let Some(done) = run.replace(bounds) {
                    quad(window, done, color);
                    count += 1;
                    if count == MAX_MINI_NOTES {
                        return;
                    }
                }
            }
            if let Some(done) = run {
                quad(window, done, color);
                count += 1;
                if count == MAX_MINI_NOTES {
                    return;
                }
            }
        }
    });
}

/// Draws the audio of `clip`: cached outlines when the clip fits in
/// `MAX_WAVE_COLUMNS`, otherwise the shared column painter.
#[allow(
    clippy::too_many_arguments,
    reason = "one call site, in the timeline paint pass"
)]
pub(crate) fn waveform(
    clip: Clip,
    body: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    peaks: &Arc<WaveformPeaks>,
    frame_scale: f64,
    color: Hsla,
    cache: &ClipCache,
    window: &mut Window,
) {
    let ClipSource::Audio {
        offset_frames,
        audio,
        ..
    } = clip.source
    else {
        return;
    };
    let look = WaveLook {
        gain_millibels: audio.gain_millibels,
        reverse: audio.reverse,
    };
    // A reversed clip counts its frames from the end of the sample.
    let source = |frames: std::ops::Range<usize>| {
        if look.reverse {
            peaks.frames - frames.end..peaks.frames - frames.start
        } else {
            frames
        }
    };
    if body.size.width <= px(0.0) || body.size.height <= px(0.0) {
        return;
    }
    let length = clip.length.0 as f64 * frame_scale;
    let whole_end = offset_frames.saturating_add(length.ceil() as u64);
    let whole_drawn = (whole_end as usize).min(peaks.frames);
    if whole_end > offset_frames && whole_drawn > offset_frames as usize {
        let share =
            (whole_drawn as u64 - offset_frames) as f64 / (whole_end - offset_frames) as f64;
        let drawn = Bounds::new(
            body.origin,
            size(body.size.width * share as f32, body.size.height),
        );
        let shown = drawn.intersect(&visible);
        if shown.size.width <= px(0.0) {
            return;
        }
        let frames = source(offset_frames as usize..whole_drawn);
        let width = f32::from(drawn.size.width);
        if let Some(columns) = cache.waveform(clip.id, peaks, frames, width, look) {
            wave_columns(&columns, drawn, shown, color, window);
            return;
        }
    }
    let start_ratio = f64::from((visible.left() - body.left()) / body.size.width);
    let end_ratio = f64::from((visible.right() - body.left()) / body.size.width);
    let start = offset_frames.saturating_add((length * start_ratio).floor() as u64);
    let end = offset_frames.saturating_add((length * end_ratio).ceil() as u64);
    let range_end = (end as usize).min(peaks.frames);
    if range_end > start as usize && end > start {
        let drawn_width =
            visible.size.width * ((range_end as u64 - start) as f64 / (end - start) as f64) as f32;
        let bounds = Bounds::new(visible.origin, size(drawn_width, visible.size.height));
        let frames = start as usize..range_end;
        if look == WaveLook::default() {
            Waveform::paint(peaks, frames, bounds, color, window);
        } else {
            let columns = measured(peaks, source(frames), f32::from(drawn_width)).with(look);
            wave_columns(&columns, bounds, bounds, color, window);
        }
    }
}

/// Paints the cached peak marks of the columns inside `visible`.
fn wave_columns(
    columns: &WaveColumns,
    drawn: Bounds<Pixels>,
    visible: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let lanes = columns.lanes.max(1);
    let count = columns.marks.len() / lanes;
    let width = f32::from(drawn.size.width);
    let first = f32::from(visible.left() - drawn.left()).max(0.0).floor() as usize;
    let last = (f32::from(visible.right() - drawn.left()).ceil().max(0.0) as usize).min(count);
    let lane_height = drawn.size.height / lanes as f32;
    for column in first..last {
        let left = drawn.left() + px(column as f32);
        let column_width = px((width - column as f32).min(1.0));
        for lane in 0..lanes {
            let (high, low) = columns.marks[column * lanes + lane];
            let top = drawn.top() + lane_height * (lane as f32 + high);
            let height = (lane_height * (low - high)).max(px(WAVE_MIN_MARK));
            window.paint_quad(fill(
                Bounds::new(point(left, top), size(column_width, height)),
                color,
            ));
        }
    }
}
