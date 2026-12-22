//! Curve view painting.

use std::f32::consts::TAU;

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, point, px};

use super::config::*;
use super::handles::{plot_area, to_screen};
use super::types::{CurveGrid, CurveStroke};
use crate::ThemeColors;

/// What one curve view paints.
pub(super) struct Picture<'a> {
    pub(super) points: &'a [[f32; 2]],
    pub(super) backdrop: &'a [[f32; 2]],
    pub(super) grid: &'a CurveGrid,
    pub(super) stroke: CurveStroke,
    pub(super) marker: Option<[f32; 2]>,
    pub(super) playhead: Option<f32>,
    /// Fill toward a centre line at `y` 0.5 instead of the bottom.
    pub(super) bipolar: bool,
    /// Draggable points, and which one is under drag.
    pub(super) handles: &'a [[f32; 2]],
    pub(super) active: Option<usize>,
}

fn segment(from: Point<Pixels>, to: Point<Pixels>, width: f32, color: Hsla, window: &mut Window) {
    let mut line = PathBuilder::stroke(px(width));
    line.move_to(from);
    line.line_to(to);
    if let Ok(line) = line.build() {
        window.paint_path(line, color);
    }
}

fn dot(centre: Point<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    let ring: Vec<Point<Pixels>> = (0..MARKER_SIDES)
        .map(|side| {
            let angle = TAU * side as f32 / MARKER_SIDES as f32;
            point(
                centre.x + px(radius * angle.cos()),
                centre.y + px(radius * angle.sin()),
            )
        })
        .collect();
    let mut fill = PathBuilder::fill();
    fill.add_polygon(&ring, true);
    if let Ok(fill) = fill.build() {
        window.paint_path(fill, color);
    }
}

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    picture: Picture<'_>,
    colors: ThemeColors,
    window: &mut Window,
) {
    let Picture {
        points,
        backdrop,
        grid,
        stroke,
        marker,
        playhead,
        bipolar,
        handles,
        active,
    } = picture;
    let inner = plot_area(bounds);
    let at = |point: [f32; 2]| -> Point<Pixels> { to_screen(bounds, point) };
    for y in &grid.horizontal {
        segment(
            at([0.0, *y]),
            at([1.0, *y]),
            GUIDE_WIDTH,
            colors.grid_beat,
            window,
        );
    }
    for x in &grid.vertical {
        segment(
            at([*x, 0.0]),
            at([*x, 1.0]),
            GUIDE_WIDTH,
            colors.grid_beat,
            window,
        );
    }
    if grid.diagonal {
        let color = colors.text_muted.opacity(DIAGONAL_ALPHA);
        segment(at([0.0, 0.0]), at([1.0, 1.0]), GUIDE_WIDTH, color, window);
    }
    let bottom = if bipolar {
        inner.origin.y + inner.size.height / 2.0
    } else {
        inner.origin.y + inner.size.height
    };
    if bipolar {
        let mut centre = PathBuilder::stroke(px(GUIDE_WIDTH));
        centre.move_to(point(inner.origin.x, bottom));
        centre.line_to(point(inner.origin.x + inner.size.width, bottom));
        if let Ok(centre) = centre.build() {
            window.paint_path(centre, colors.grid_bar);
        }
    }
    let fill_under = |line: &[[f32; 2]], color, window: &mut Window| {
        let mut area: Vec<Point<Pixels>> = line.iter().copied().map(at).collect();
        let (first, last) = (area[0].x, area[area.len() - 1].x);
        area.push(point(last, bottom));
        area.push(point(first, bottom));
        let mut fill = PathBuilder::fill();
        fill.add_polygon(&area, true);
        if let Ok(fill) = fill.build() {
            window.paint_path(fill, color);
        }
    };
    if backdrop.len() >= 2 {
        fill_under(backdrop, colors.text_muted.opacity(BACKDROP_ALPHA), window);
    }
    if points.len() >= 2 {
        match stroke {
            CurveStroke::Segments => {
                for [from, to] in points.as_chunks::<2>().0 {
                    segment(at(*from), at(*to), LINE_WIDTH, colors.accent, window);
                }
            }
            CurveStroke::Filled | CurveStroke::Line => {
                if stroke == CurveStroke::Filled {
                    fill_under(points, colors.accent.opacity(FILL_ALPHA), window);
                }
                let mut line = PathBuilder::stroke(px(LINE_WIDTH));
                line.move_to(at(points[0]));
                for point in &points[1..] {
                    line.line_to(at(*point));
                }
                if let Ok(line) = line.build() {
                    window.paint_path(line, colors.accent);
                }
            }
        }
    }
    if let Some(x) = playhead {
        paint_playhead(bounds, x, colors, window);
    }
    if let Some(marker) = marker {
        let centre = at(marker);
        dot(
            centre,
            MARKER_HALO,
            colors.accent.opacity(MARKER_HALO_ALPHA),
            window,
        );
        dot(centre, MARKER_RADIUS, colors.text, window);
    }
    for (index, handle) in handles.iter().enumerate() {
        let centre = at(*handle);
        if active == Some(index) {
            dot(
                centre,
                HANDLE_ACTIVE_RADIUS + 1.0,
                colors.accent.opacity(MARKER_HALO_ALPHA),
                window,
            );
            dot(centre, HANDLE_ACTIVE_RADIUS, colors.text, window);
        } else {
            dot(centre, HANDLE_RADIUS + 1.0, colors.background, window);
            dot(centre, HANDLE_RADIUS, colors.accent, window);
        }
    }
}

/// A vertical playhead line at `x` 0 to 1 across the plot.
fn paint_playhead(bounds: Bounds<Pixels>, x: f32, colors: ThemeColors, window: &mut Window) {
    let left = bounds.origin.x + px(INSET);
    let width = bounds.size.width - px(INSET * 2.0);
    let at = left + width * x.clamp(0.0, 1.0);
    let mut line = PathBuilder::stroke(px(PLAYHEAD_WIDTH));
    line.move_to(point(at, bounds.origin.y + px(INSET)));
    line.line_to(point(at, bounds.origin.y + bounds.size.height - px(INSET)));
    if let Ok(line) = line.build() {
        window.paint_path(line, colors.playhead);
    }
}
