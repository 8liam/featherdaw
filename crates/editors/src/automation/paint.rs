//! Envelope canvas painting.

use gpui::{Bounds, PathBuilder, Pixels, Window, fill, point, px, size};
use studio_core::{AutomationPoint, PPQ, value_at};
use studio_ui::ThemeColors;

use super::config::*;
use super::model::{Frame, handle};

/// Paints the beat grid, the envelope line, the points and their handles.
pub(super) fn paint(
    bounds: Bounds<Pixels>,
    points: &[AutomationPoint],
    frame: Frame,
    selected: Option<usize>,
    colors: ThemeColors,
    window: &mut Window,
) {
    window.paint_quad(fill(bounds, colors.panel));
    let origin = bounds.origin;
    let beats = (frame.span / f64::from(PPQ)).floor() as u64;
    for beat in 1..=beats {
        let x = frame.x((beat * u64::from(PPQ)) as f64);
        let line = Bounds::new(
            origin + point(px(x), px(0.0)),
            size(px(1.0), bounds.size.height),
        );
        window.paint_quad(fill(line, colors.grid_beat.opacity(GRID_ALPHA)));
    }
    if points.is_empty() {
        return;
    }
    let mut line = PathBuilder::stroke(px(LINE_WIDTH));
    let mut x = 0.0;
    let mut started = false;
    while x <= frame.width {
        let value = value_at(points, frame.tick(x)).unwrap_or(0.0);
        let at = origin + point(px(x), px(frame.y(value)));
        if started {
            line.line_to(at);
        } else {
            line.move_to(at);
            started = true;
        }
        x += LINE_STEP;
    }
    if let Ok(path) = line.build() {
        window.paint_path(path, colors.accent);
    }
    for index in 0..points.len().saturating_sub(1) {
        if let Some((hx, hy)) = handle(points, index, frame) {
            let box_ = Bounds::new(
                origin + point(px(hx - HANDLE_SIZE * 0.5), px(hy - HANDLE_SIZE * 0.5)),
                size(px(HANDLE_SIZE), px(HANDLE_SIZE)),
            );
            window.paint_quad(
                fill(box_, colors.panel)
                    .corner_radii(px(HANDLE_SIZE * 0.5))
                    .border_widths(px(1.0))
                    .border_color(colors.text_muted),
            );
        }
    }
    for (index, point_) in points.iter().enumerate() {
        let x = frame.x(point_.time.0 as f64);
        let y = frame.y(point_.value);
        let box_ = Bounds::new(
            origin + point(px(x - POINT_SIZE * 0.5), px(y - POINT_SIZE * 0.5)),
            size(px(POINT_SIZE), px(POINT_SIZE)),
        );
        let color = if selected == Some(index) {
            colors.note_selected
        } else {
            colors.text
        };
        window.paint_quad(fill(box_, color));
    }
}
