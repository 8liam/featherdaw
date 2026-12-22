//! Sample view painting.

use gpui::{Bounds, PathBuilder, Pixels, Window, fill, point, px, size};

use super::config::*;
use super::types::SampleView;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    view: &SampleView,
    colors: ThemeColors,
    window: &mut Window,
) {
    let left = bounds.origin.x + px(INSET);
    let top = bounds.origin.y + px(INSET);
    let width = bounds.size.width - px(INSET * 2.0);
    let height = bounds.size.height - px(INSET * 2.0);
    let mid = top + height / 2.0;
    let at = |share: f32| left + width * share.clamp(0.0, 1.0);
    if let Some([from, to]) = view.region {
        let (from, to) = (from.min(to), from.max(to));
        window.paint_quad(fill(
            Bounds::new(point(at(from), top), size(at(to) - at(from), height)),
            colors.accent.opacity(REGION_ALPHA),
        ));
    }
    window.paint_quad(fill(
        Bounds::new(point(left, mid), size(width, px(1.0))),
        colors.grid_beat,
    ));
    let count = view.peaks.len();
    if count > 0 {
        let column = width / count as f32;
        for (index, peak) in view.peaks.iter().enumerate() {
            let share = (index as f32 + 0.5) / count as f32;
            let inside = (view.start..=view.end).contains(&share);
            let color = if inside {
                colors.clip_audio
            } else {
                colors.clip_audio.opacity(OUTSIDE_ALPHA)
            };
            let half = (height / 2.0 * peak.clamp(0.0, 1.0)).max(px(0.5));
            window.paint_quad(fill(
                Bounds::new(
                    point(left + column * index as f32, mid - half),
                    size(column.max(px(1.0)), half * 2.0),
                ),
                color,
            ));
        }
    }
    if view.looped {
        window.paint_quad(fill(
            Bounds::new(
                point(at(view.start), top),
                size(at(view.end) - at(view.start), px(LOOP_BAR)),
            ),
            colors.accent,
        ));
    }
    for share in &view.markers {
        let x = at(*share);
        let line = size(px(SLICE_WIDTH), height);
        let grip = size(px(SLICE_GRIP), px(SLICE_GRIP));
        for (origin, size) in [
            (point(x, top), line),
            (point(x - px((SLICE_GRIP - SLICE_WIDTH) / 2.0), top), grip),
        ] {
            window.paint_quad(fill(Bounds::new(origin, size), colors.accent));
        }
    }
    for share in [view.start, view.end] {
        window.paint_quad(fill(
            Bounds::new(
                point(at(share) - px(MARKER_WIDTH / 2.0), top),
                size(px(MARKER_WIDTH), height),
            ),
            colors.playhead,
        ));
    }
    // A flag on the marker playback leaves from, pointing the way it runs.
    let (base, tip) = if view.reversed {
        (at(view.end), at(view.end) - px(FLAG))
    } else {
        (at(view.start), at(view.start) + px(FLAG))
    };
    let mut flag = PathBuilder::fill();
    flag.add_polygon(
        &[
            point(base, top),
            point(tip, top + px(FLAG / 2.0)),
            point(base, top + px(FLAG)),
        ],
        true,
    );
    if let Ok(flag) = flag.build() {
        window.paint_path(flag, colors.playhead);
    }
}
