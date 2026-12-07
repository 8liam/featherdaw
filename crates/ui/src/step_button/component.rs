//! Step pad rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};

use super::{config::CORNER, paint::pad, types::StepButton};
use crate::theme::theme;

impl RenderOnce for StepButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = theme(cx);
        let mut element = div()
            .id(self.id)
            .w(palette.sizes.step_width)
            .h(palette.sizes.step_height)
            .rounded(px(CORNER))
            .border_1()
            .border_color(palette.colors.border)
            .bg(pad(palette.colors, self.on, self.accent, self.index));
        if let Some(toggle) = self.on_toggle {
            element = element.cursor_pointer().on_click(move |_, window, cx| {
                toggle(!self.on, window, cx);
                cx.stop_propagation();
            });
        }
        element
    }
}
