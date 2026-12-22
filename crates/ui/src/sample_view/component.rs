//! Sample view rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use super::{config::*, paint::paint, types::SampleView};
use crate::theme::theme;

impl RenderOnce for SampleView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors.unwrap_or(theme(cx).colors).for_pictures();
        let (width, fill) = (self.width, self.fill);
        let height = self.height.unwrap_or(px(DEFAULT_HEIGHT));
        let frame = div()
            .map(|frame| {
                if fill {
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
