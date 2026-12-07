//! Knob rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::{Knob, KnobSize};
use crate::theme::theme;

impl RenderOnce for Knob {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): paint the arc and wire the drag gestures.
        let theme = theme(cx);
        let diameter = match self.size {
            KnobSize::Small => theme.sizes.knob_small,
            KnobSize::Large => theme.sizes.knob_large,
        };
        div()
            .id(self.id)
            .size(diameter)
            .rounded_full()
            .bg(theme.colors.step_off)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
