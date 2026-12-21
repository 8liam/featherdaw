//! Curve view rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, canvas, div, px,
};

use super::{
    config::*,
    paint::{paint, paint_marker},
    types::CurveView,
};
use crate::theme::theme;

impl RenderOnce for CurveView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx).colors;
        let (points, backdrop, marker) = (self.points, self.backdrop, self.marker);
        let frame = div()
            .h(self.height.unwrap_or(px(DEFAULT_HEIGHT)))
            .rounded(px(CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        paint(bounds, &points, &backdrop, colors, window);
                        if let Some(x) = marker {
                            paint_marker(bounds, x, colors, window);
                        }
                    },
                )
                .size_full(),
            );
        match self.width {
            Some(width) => frame.w(width),
            None => frame.w_full(),
        }
    }
}
