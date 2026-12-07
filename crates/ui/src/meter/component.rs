//! Meter rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    div,
};

use super::config::LABEL;
use super::types::{Meter, Orientation};
use crate::theme::theme;

impl RenderOnce for Meter {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // STUB(B): paint the bars, color zones and peak hold.
        let theme = theme(cx);
        let length = self.length.unwrap_or(theme.sizes.fader_height);
        let (width, height) = match self.orientation {
            Orientation::Horizontal => (length, theme.sizes.meter_width),
            Orientation::Vertical => (theme.sizes.meter_width, length),
        };
        div()
            .id(self.id)
            .w(width)
            .h(height)
            .bg(theme.colors.step_off)
            .text_color(theme.colors.text_muted)
            .child(LABEL)
    }
}
