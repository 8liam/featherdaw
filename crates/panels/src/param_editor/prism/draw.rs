//! The Prism editor's displays: a wavetable with its neighbouring frames
//! stacked behind it, and curves for filters, LFOs and envelopes.

use gpui::{
    AnyElement, Bounds, IntoElement, ParentElement as _, PathBuilder, Pixels, Point, Styled as _,
    Window, canvas, div, fill, point, px, size,
};
use studio_plugin::builtin::prism_preview::PreviewPoint;

use super::config::*;
use crate::param_editor::visual_view::line;

/// A display `[width, height]` that paints with `paint`.
fn panel(
    palette: Palette,
    [width, height]: [f32; 2],
    paint: impl Fn(Bounds<Pixels>, &mut Window) + 'static,
) -> AnyElement {
    div()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px(CORNER))
        .border_1()
        .border_color(palette.border)
        .bg(palette.display)
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| paint(bounds, window),
            )
            .size_full(),
        )
        .into_any_element()
}

/// Faint horizontal guides.
fn grid(palette: Palette, bounds: Bounds<Pixels>, window: &mut Window) {
    for guide in 1..=GRID_LINES {
        let y = bounds.origin.y + bounds.size.height * (guide as f32 / (GRID_LINES + 1) as f32);
        window.paint_quad(fill(
            Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, px(1.0))),
            palette.grid,
        ));
    }
}

/// A wavetable display. `frames` run from the farthest back frame to the
/// current one, which is drawn last and brightest; each frame is one cycle
/// from -1.0 to 1.0.
pub(super) fn wavetable(
    palette: Palette,
    frames: Vec<Vec<f32>>,
    dimensions: [f32; 2],
) -> AnyElement {
    panel(palette, dimensions, move |bounds, window| {
        grid(palette, bounds, window);
        let count = frames.len();
        for (index, cycle) in frames.iter().enumerate() {
            let depth = (count - 1 - index) as f32;
            let current = depth == 0.0;
            let color = if current {
                palette.accent
            } else {
                let fade = 1.0 - depth / count as f32;
                palette.accent.opacity(BACK_FRAME_ALPHA * fade)
            };
            let points = cycle_points(cycle, bounds, depth);
            line(&points, color, window);
        }
    })
}

/// The points of `cycle`, shifted right and up by `depth` frames and
/// narrowed so the stack reads as receding.
fn cycle_points(cycle: &[f32], bounds: Bounds<Pixels>, depth: f32) -> Vec<Point<Pixels>> {
    let (width, height) = (bounds.size.width, bounds.size.height);
    let depth_share = BACK_FRAMES as f32 * FRAME_SHIFT_X;
    let left = bounds.origin.x + width * (depth * FRAME_SHIFT_X);
    let span = width * (1.0 - depth_share);
    let mid = bounds.origin.y + height * (0.5 + BACK_FRAMES as f32 * FRAME_SHIFT_Y / 2.0)
        - height * (depth * FRAME_SHIFT_Y);
    let amplitude = height * (0.5 - BACK_FRAMES as f32 * FRAME_SHIFT_Y / 2.0) * 0.9;
    let last = cycle.len().saturating_sub(1).max(1) as f32;
    cycle
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let x = left + span * (index as f32 / last);
            point(x, mid - amplitude * sample.clamp(-1.0, 1.0))
        })
        .collect()
}

/// A curve display: points with x and y from 0.0 to 1.0, y up, filled below.
pub(super) fn curve(
    palette: Palette,
    points: Vec<PreviewPoint>,
    dimensions: [f32; 2],
) -> AnyElement {
    panel(palette, dimensions, move |bounds, window| {
        grid(palette, bounds, window);
        if points.len() < 2 {
            return;
        }
        let at = |[x, y]: PreviewPoint| {
            point(
                bounds.origin.x + bounds.size.width * x.clamp(0.0, 1.0),
                bounds.origin.y + bounds.size.height * (1.0 - y.clamp(0.0, 1.0)),
            )
        };
        let stroke: Vec<Point<Pixels>> = points.iter().copied().map(at).collect();
        let bottom = bounds.origin.y + bounds.size.height;
        let mut area = stroke.clone();
        if let (Some(first), Some(last)) = (stroke.first(), stroke.last()) {
            area.push(point(last.x, bottom));
            area.push(point(first.x, bottom));
        }
        let mut under = PathBuilder::fill();
        under.add_polygon(&area, true);
        if let Ok(under) = under.build() {
            window.paint_path(under, palette.accent.opacity(FILL_ALPHA));
        }
        line(&stroke, palette.accent, window);
    })
}
