//! Step button rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::StepButton;
use crate::theme::theme;

impl RenderOnce for StepButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): on and off states and click handling.
        let theme = theme(cx);
        div()
            .id(self.id)
            .w(theme.sizes.step_width)
            .h(theme.sizes.step_height)
            .bg(theme.colors.step_off)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
