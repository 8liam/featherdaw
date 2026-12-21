//! Curve view rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    config::*,
    paint::{Picture, paint},
    types::CurveView,
};
use crate::theme::theme;

impl RenderOnce for CurveView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx).colors.for_pictures();
        let (points, backdrop, grid) = (self.points, self.backdrop, self.grid);
        let (stroke, marker) = (self.stroke, self.marker);
        let playhead = self.playhead;
        let bipolar = self.bipolar;
        let height = self.height.unwrap_or(px(DEFAULT_HEIGHT));
        let frame = div()
            .map(|frame| {
                if self.fill {
                    frame.h_full().min_h(height)
                } else {
                    frame.h(height)
                }
            })
            .rounded(px(CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let picture = Picture {
                            points: &points,
                            backdrop: &backdrop,
                            grid: &grid,
                            stroke,
                            marker,
                            playhead,
                            bipolar,
                        };
                        paint(bounds, picture, colors, window);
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
