//! Key strip rendering.

use gpui::{
    App, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window, canvas, div, px,
};

use super::{config::*, paint::paint, types::KeyStrip};
use crate::theme::theme;

impl RenderOnce for KeyStrip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors.unwrap_or(theme(cx).colors);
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
