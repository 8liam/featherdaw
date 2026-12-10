//! Glyph element.

use gpui::{App, IntoElement, RenderOnce, Styled as _, Window, canvas, px};

use super::{config::DEFAULT_SIZE, paint::paint, types::FlGlyph};
use crate::theme::theme;

impl RenderOnce for FlGlyph {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(theme(cx).colors.text);
        let icon = self.icon;
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint(icon, bounds, color, window),
        )
        .size(self.size.unwrap_or(px(DEFAULT_SIZE)))
        .flex_shrink_0()
    }
}
