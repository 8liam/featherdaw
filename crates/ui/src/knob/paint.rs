//! Rotary control arc and pointer.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, point, px};

use super::config::*;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    value: f32,
    bipolar: bool,
    colors: ThemeColors,
    window: &mut Window,
) {
    let center = bounds.center();
    let radius = bounds.size.width * ARC_RADIUS;
    let at = |fraction: f32, scale: f32| {
        let angle = ARC_START + fraction * ARC_SWEEP;
        center
            + point(
                radius * (angle.cos() * scale),
                radius * (angle.sin() * scale),
            )
    };
    let mut arc = |start: f32, end: f32, color: Hsla| {
        let mut path = PathBuilder::stroke(px(ARC_WIDTH));
        path.move_to(at(start, 1.0));
        for step in 1..=ARC_SEGMENTS {
            path.line_to(at(
                start + (end - start) * step as f32 / ARC_SEGMENTS as f32,
                1.0,
            ));
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    arc(0.0, 1.0, colors.border);
    arc(if bipolar { 0.5 } else { 0.0 }, value, colors.accent);
    let mut pointer = PathBuilder::stroke(px(ARC_WIDTH));
    pointer.move_to(at(value, POINTER_START));
    pointer.line_to(at(value, POINTER_END));
    if let Ok(pointer) = pointer.build() {
        window.paint_path(pointer, colors.text);
    }
}
