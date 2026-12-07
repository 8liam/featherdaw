//! Waveform rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::Waveform;
use crate::theme::theme;

impl RenderOnce for Waveform {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): paint from the matching peak level.
        let theme = theme(cx);
        div()
            .id(self.id)
            .size_full()
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
