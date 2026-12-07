//! Fader track and cap.

use gpui::{Bounds, Pixels, Window, fill, point, px, size};

use super::config::*;
use crate::ThemeColors;

pub(super) fn paint(bounds: Bounds<Pixels>, value: f32, colors: ThemeColors, window: &mut Window) {
    let cap = px(CAP_HEIGHT).min(bounds.size.height);
    let x = bounds.center().x;
    let top = bounds.origin.y + cap / 2.0;
    let travel = bounds.size.height - cap;
    let y = top + travel * (1.0 - value);
    let track = px(TRACK_WIDTH);
    window.paint_quad(fill(
        Bounds::new(point(x - track / 2.0, top), size(track, travel)),
        colors.border,
    ));
    window.paint_quad(fill(
        Bounds::new(point(x - track / 2.0, y), size(track, top + travel - y)),
        colors.accent,
    ));
    let width = (bounds.size.width - px(CAP_INSET * 2.0)).max(px(0.0));
    let left = x - width / 2.0;
    window.paint_quad(fill(
        Bounds::new(point(left, y - cap / 2.0), size(width, cap)),
        colors.panel_header,
    ));
    window.paint_quad(fill(
        Bounds::new(point(left, y), size(width, px(CAP_LINE))),
        colors.text_muted,
    ));
}
