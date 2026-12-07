//! Floating panel resize grip.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Window, point, px};

use super::config::{GRIP_INSET, GRIP_STROKE};

pub(super) fn grip(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let end = bounds.bottom_right() - point(px(GRIP_INSET), px(GRIP_INSET));
    let mut path = PathBuilder::stroke(px(GRIP_STROKE));
    for line in [1.0, 2.0] {
        let offset = px(GRIP_INSET * line);
        path.move_to(end - point(offset, px(0.0)));
        path.line_to(end - point(px(0.0), offset));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
