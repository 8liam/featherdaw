//! Clip indicator rendering.

use crate::TooltipExt as _;
use gpui::{
    App, InteractiveElement as _, IntoElement, MouseButton, RenderOnce, Role,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::config::{HEIGHT, RADIUS};
use super::types::ClipIndicator;
use crate::control::ControlExt as _;
use crate::theme::theme;

impl RenderOnce for ClipIndicator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let mut element = div()
            .id(self.id)
            .w(self.width.unwrap_or(palette.sizes.meter_width))
            .h(px(HEIGHT))
            .rounded(px(RADIUS))
            .bg(if self.clipped {
                palette.colors.meter_high
            } else {
                palette.colors.border
            });
        if let Some(tooltip) = self.tooltip {
            element = element.tip(tooltip.clone());
        }
        if let Some(reset) = self.on_reset {
            element = element
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| reset(window, cx));
            // An unlit light has nothing to reset.
            if self.clipped {
                element = element.control(Role::Button, cx);
            }
        }
        element
    }
}
