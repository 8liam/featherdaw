//! LCD rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::types::Lcd;
use crate::theme::theme;

impl RenderOnce for Lcd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): FL-style digits, drag and edge clicks.
        let theme = theme(cx);
        div()
            .id(self.id)
            .bg(theme.colors.border)
            .text_color(theme.colors.accent)
            .child(self.text)
    }
}
