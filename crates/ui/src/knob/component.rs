//! Knob rendering.

use crate::TooltipExt as _;
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, prelude::FluentBuilder as _,
    px,
};

use super::config::COMPACT_DIAMETER;

use super::paint::paint;
use super::types::{Knob, KnobSize, ValueControl, ValueGesture, with_context_menu};
use crate::theme::theme;

impl RenderOnce for Knob {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let colors = self.colors.unwrap_or(palette.colors);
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
            step: self.step,
            tab_stop: self.tab_stop,
            page_wheel: self.page_wheel,
            change: self.on_change,
            commit: self.on_commit,
        };
        let drag = control.clone();
        let element = control.bind(
            div().id(self.id).size(diameter).rounded_full().child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        paint(bounds, shown, self.bipolar, colors, window);
                        drag.watch_drag(window);
                    },
                )
                .size_full(),
            ),
            cx,
        );
        let text = self.value_text.map(|text| text(value));
        let tooltip = self.label.as_ref().map(|label| match &text {
            Some(text) => crate::format::labeled(label, text),
            None => label.clone(),
        });
        let element = match tooltip.filter(|_| !menu_open.get()) {
            Some(tooltip) => element.tip(tooltip),
            None => element,
        };
        // The name stays the same while the value changes.
        let element = element
            .when_some(self.label, |element, label| element.aria_label(label))
            .when_some(text, |element, text| element.aria_value(text));
        with_context_menu(element, self.context, Some(menu_open))
    }
}
