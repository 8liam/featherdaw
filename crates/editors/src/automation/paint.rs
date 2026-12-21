//! Envelope canvas painting.

use std::collections::BTreeSet;

use gpui::{Bounds, PathBuilder, Pixels, Window, fill, point, px, size};
use studio_core::{AutomationPoint, Tick, TimeSignature, value_at};
use studio_ui::ThemeColors;

use super::config::*;
use super::model::{Frame, grid_lines, handle};
use crate::shared::snap::LineKind;

/// What the canvas draws over the envelope.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Overlay {
    pub(super) selected: BTreeSet<usize>,
    /// Corners of the box a Shift-drag is selecting with.
    pub(super) select_box: Option<((f32, f32), (f32, f32))>,
    /// Where Paste puts points.
    pub(super) cursor: Tick,
}

/// Paints the bar and beat grid, the paste cursor, the envelope line, the
/// points and their handles, and the selection box.
pub(super) fn paint(
    bounds: Bounds<Pixels>,
    points: &[AutomationPoint],
    frame: Frame,
    signature: TimeSignature,
    overlay: &Overlay,
    colors: ThemeColors,
    window: &mut Window,
) {
    window.paint_quad(fill(bounds, colors.panel));
    let origin = bounds.origin;
    for (tick, kind) in grid_lines(frame, signature) {
        let x = frame.x(tick as f64);
        let line = Bounds::new(
            origin + point(px(x), px(0.0)),
            size(px(1.0), bounds.size.height),
        );
        let color = match kind {
            LineKind::Bar => colors.grid_bar,
            LineKind::Beat | LineKind::Step => colors.grid_beat,
        };
        window.paint_quad(fill(line, color.opacity(GRID_ALPHA)));
    }
    let cursor = Bounds::new(
        origin + point(px(frame.x(overlay.cursor.0 as f64)), px(0.0)),
        size(px(CURSOR_WIDTH), bounds.size.height),
    );
    window.paint_quad(fill(cursor, colors.text_muted));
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
        let color = if overlay.selected.contains(&index) {
            colors.note_selected
        } else {
            colors.text
        };
        window.paint_quad(fill(box_, color));
    }
    if let Some(((ax, ay), (bx, by))) = overlay.select_box {
        let area = Bounds::new(
            origin + point(px(ax.min(bx)), px(ay.min(by))),
            size(px((ax - bx).abs()), px((ay - by).abs())),
        );
        window.paint_quad(
            fill(area, colors.accent.opacity(SELECT_ALPHA))
                .border_widths(px(1.0))
                .border_color(colors.accent),
        );
    }
}
