//! Curve view painting.

use gpui::{Bounds, PathBuilder, Pixels, Point, Window, point, px};

use super::config::*;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    points: &[[f32; 2]],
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
    if points.len() < 2 {
        return;
    }
    let at = |[x, y]: [f32; 2]| -> Point<Pixels> {
        point(
            inner.origin.x + inner.size.width * x.clamp(0.0, 1.0),
            inner.origin.y + inner.size.height * (1.0 - y.clamp(0.0, 1.0)),
        )
    };
    let bottom = inner.origin.y + inner.size.height;
    let mut area: Vec<Point<Pixels>> = points.iter().copied().map(at).collect();
    let (first, last) = (area[0].x, area[area.len() - 1].x);
    area.push(point(last, bottom));
    area.push(point(first, bottom));
    let mut fill = PathBuilder::fill();
    fill.add_polygon(&area, true);
    if let Ok(fill) = fill.build() {
        window.paint_path(fill, colors.accent.opacity(FILL_ALPHA));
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
