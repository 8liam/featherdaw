//! Curve view painting.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px};

use super::config::*;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    points: &[[f32; 2]],
    backdrop: &[[f32; 2]],
    colors: ThemeColors,
    window: &mut Window,
) {
    let inner = Bounds {
        origin: bounds.origin + point(px(INSET), px(INSET)),
        size: gpui::size(
            bounds.size.width - px(INSET * 2.0),
            bounds.size.height - px(INSET * 2.0),
        ),
    };
    for guide in 1..=GUIDES {
        let y = inner.origin.y + inner.size.height * (guide as f32 / (GUIDES + 1) as f32);
        let mut line = PathBuilder::stroke(px(GUIDE_WIDTH));
        line.move_to(point(inner.origin.x, y));
        line.line_to(point(inner.origin.x + inner.size.width, y));
        if let Ok(line) = line.build() {
            window.paint_path(line, colors.grid_beat);
        }
    }
    let at = |[x, y]: [f32; 2]| -> Point<Pixels> {
        point(
            inner.origin.x + inner.size.width * x.clamp(0.0, 1.0),
            inner.origin.y + inner.size.height * (1.0 - y.clamp(0.0, 1.0)),
        )
    };
    let bottom = inner.origin.y + inner.size.height;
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
    if points.len() < 2 {
        return;
    }
    fill_under(points, colors.accent.opacity(FILL_ALPHA), window);
    let mut line = PathBuilder::stroke(px(LINE_WIDTH));
    line.move_to(at(points[0]));
    for point in &points[1..] {
        line.line_to(at(*point));
    }
    if let Ok(line) = line.build() {
        window.paint_path(line, colors.accent);
    }
}

/// A vertical playhead line at `x` 0 to 1 across the plot.
pub(super) fn paint_marker(
    bounds: Bounds<Pixels>,
    x: f32,
    colors: ThemeColors,
    window: &mut Window,
) {
    let left = bounds.origin.x + px(INSET);
    let width = bounds.size.width - px(INSET * 2.0);
    let at = left + width * x.clamp(0.0, 1.0);
    let mut line = PathBuilder::stroke(px(MARKER_WIDTH));
    line.move_to(point(at, bounds.origin.y + px(INSET)));
    line.line_to(point(at, bounds.origin.y + bounds.size.height - px(INSET)));
    if let Ok(line) = line.build() {
        window.paint_path(line, colors.playhead);
    }
}
