//! Sample view rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, canvas, div, px,
};

use super::{config::*, paint::paint, types::SampleView};
use crate::theme::theme;

impl RenderOnce for SampleView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx).colors.for_pictures();
        let (width, height) = (self.width, self.height);
        let frame = div()
            .h(height.unwrap_or(px(DEFAULT_HEIGHT)))
            .rounded(px(CORNER))
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| paint(bounds, &self, colors, window),
                )
                .size_full(),
            );
        match width {
            Some(width) => frame.w(width),
            None => frame.w_full(),
        }
    }
}
