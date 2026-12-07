//! Tool button rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::ToolButton;
use crate::theme::theme;

impl RenderOnce for ToolButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): icon, active state, tooltip and click.
        let theme = theme(cx);
        div()
            .id(self.id)
            .w(theme.sizes.step_height)
            .h(theme.sizes.step_height)
            .bg(theme.colors.step_off)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
