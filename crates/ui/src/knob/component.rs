//! Knob rendering.

use gpui::component::tooltip::Tooltip;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};

use super::config::COMPACT_DIAMETER;

use super::paint::paint;
use super::types::{Knob, KnobSize, ValueControl, ValueGesture, with_context_menu};
use crate::theme::theme;

impl RenderOnce for Knob {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let diameter = match self.size {
            KnobSize::Small => palette.sizes.knob_small,
            KnobSize::Large => palette.sizes.knob_large,
            KnobSize::Compact => px(COMPACT_DIAMETER),
        };
        let state = ValueGesture::state(self.id.clone(), window, cx);
        let value = self.value.clamp(0.0, 1.0);
        let shown = state.read(cx).displayed(value);
        let menu_open = state.read(cx).menu_open.clone();
        let control = ValueControl {
            state,
            value,
            default: self.default_value,
            change: self.on_change,
            commit: self.on_commit,
        };
        let drag = control.clone();
        let element = control.bind(
            div()
                .id(self.id)
                .size(diameter)
                .rounded_full()
                .bg(palette.colors.panel_header)
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, _| {
                            paint(bounds, shown, self.bipolar, palette.colors, window);
                            drag.watch_drag(window);
                        },
                    )
                    .size_full(),
                ),
        );
        let tooltip = self.label.map(|label| match &self.value_text {
            Some(text) => crate::format::labeled(&label, &text(value)),
            None => label,
        });
        let element = if let Some(label) = tooltip.filter(|_| !menu_open.get()) {
            element.tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        } else {
            element
        };
        with_context_menu(element, self.context, Some(menu_open))
    }
}
