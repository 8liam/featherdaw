//! Fader groove and cap.

use gpui::{Bounds, Pixels, Window, fill, point, px, size};

use super::config::*;
use crate::ThemeColors;

pub(super) fn paint(
    bounds: Bounds<Pixels>,
    value: f32,
    selected: bool,
    colors: ThemeColors,
    window: &mut Window,
) {
    let cap = px(CAP_HEIGHT).min(bounds.size.height);
    let x = bounds.center().x;
    let top = bounds.origin.y + cap / 2.0;
    let travel = bounds.size.height - cap;
    let y = top + travel * (1.0 - value);
    let track = px(TRACK_WIDTH);
    window.paint_quad(
        fill(
            Bounds::new(
                point(x - track / 2.0, bounds.top()),
                size(track, bounds.size.height),
            ),
            colors.led_off,
        )
        .corner_radii(px(1.0)),
    );
    let width = (bounds.size.width - px(CAP_INSET * 2.0)).max(px(0.0));
    let left = x - width / 2.0;
    let face = if selected {
        colors.fader_cap_selected
    } else {
        colors.fader_cap
    };
    window.paint_quad(
        fill(
            Bounds::new(point(left, y - cap / 2.0), size(width, cap)),
            face,
        )
        .corner_radii(px(CAP_CORNER)),
    );
    window.paint_quad(
        fill(
            Bounds::new(
                point(left + px(CAP_INSET), y - px(CAP_LINE / 2.0)),
                size((width - px(CAP_INSET * 2.0)).max(px(0.0)), px(CAP_LINE)),
            ),
            if selected {
                colors.accent_ink
            } else {
                colors.panel
            },
        )
        .corner_radii(px(CAP_LINE / 2.0)),
    );
}
