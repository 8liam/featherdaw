//! The edges and corners that resize a panel.

use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Styled as _, canvas, div, px,
};

use super::config::{CORNER_SIZE, EDGE_SIZE, RESIZE_SIZE};
use super::paint::grip;
use super::types::FloatingPanel;
use crate::panel_snap::Edges;
use crate::theme::theme;

const LEFT: Edges = Edges {
    left: true,
    top: false,
    right: false,
    bottom: false,
};
const RIGHT: Edges = Edges {
    left: false,
    top: false,
    right: true,
    bottom: false,
};
const TOP: Edges = Edges {
    left: false,
    top: true,
    right: false,
    bottom: false,
};
const BOTTOM: Edges = Edges {
    left: false,
    top: false,
    right: false,
    bottom: true,
};
const BOTTOM_RIGHT: Edges = Edges {
    bottom: true,
    ..RIGHT
};
/// What resizes, those on top last.
const HANDLES: [Edges; 8] = [
    LEFT,
    RIGHT,
    TOP,
    BOTTOM,
    Edges { top: true, ..LEFT },
    Edges { top: true, ..RIGHT },
    Edges {
        bottom: true,
        ..LEFT
    },
    BOTTOM_RIGHT,
];

/// The cursor of a resize.
pub(super) fn cursor(edges: Edges) -> CursorStyle {
    let across = edges.left || edges.right;
    let down = edges.top || edges.bottom;
    match (across, down) {
        (true, true) if edges.left == edges.top => CursorStyle::ResizeUpLeftDownRight,
        (true, true) => CursorStyle::ResizeUpRightDownLeft,
        (_, true) => CursorStyle::ResizeUpDown,
        _ => CursorStyle::ResizeLeftRight,
    }
}

impl FloatingPanel {
    /// The strips along the edges and the squares in the corners. The bottom
    /// right one is larger and shows a grip.
    pub(super) fn resize_handles(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let color = theme(cx).colors.text_muted;
        HANDLES
            .into_iter()
            .map(|edges| {
                let corner = (edges.left || edges.right) && (edges.top || edges.bottom);
                let depth = px(match edges {
                    BOTTOM_RIGHT => RESIZE_SIZE,
                    _ if corner => CORNER_SIZE,
                    _ => EDGE_SIZE,
                });
                let mut handle = div().absolute().cursor(cursor(edges)).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event, _, cx| this.begin(event, Some(edges), cx)),
                );
                handle = if edges.left {
                    handle.left_0()
                } else if edges.right {
                    handle.right_0()
                } else {
                    handle.w_full()
                };
                handle = if edges.top {
                    handle.top_0()
                } else if edges.bottom {
                    handle.bottom_0()
                } else {
                    handle.h_full()
                };
                if edges.left || edges.right {
                    handle = handle.w(depth);
                }
                if edges.top || edges.bottom {
                    handle = handle.h(depth);
                }
                if edges == BOTTOM_RIGHT {
                    handle = handle.child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, _| grip(bounds, color, window),
                        )
                        .size_full(),
                    );
                }
                handle.into_any_element()
            })
            .collect()
    }
}
