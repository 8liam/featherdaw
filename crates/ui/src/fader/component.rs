//! Fader rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::Fader;
use crate::theme::theme;

impl RenderOnce for Fader {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): paint the track and cap and wire the drag gestures.
        let theme = theme(cx);
        div()
            .id(self.id)
            .w(theme.sizes.fader_width)
            .h(self.height.unwrap_or(theme.sizes.fader_height))
            .bg(theme.colors.step_off)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
