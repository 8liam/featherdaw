//! Fader rendering.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Styled as _, Window,
    canvas, div,
};

use super::{paint::paint, types::Fader};
use crate::knob::{ValueControl, ValueGesture, with_context_menu};
use crate::theme::theme;

impl RenderOnce for Fader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let state = ValueGesture::state(self.id.clone(), window, cx);
        let value = self.value.clamp(0.0, 1.0);
        let shown = state.read(cx).displayed(value);
        let selected = self.selected;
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
                .w(palette.sizes.fader_width)
                .h(self.height.unwrap_or(palette.sizes.fader_height))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, (), window, _| {
                            paint(bounds, shown, selected, palette.colors, window);
                            drag.watch_drag(window);
                        },
                    )
                    .size_full(),
                ),
        );
        with_context_menu(element, self.context, None)
    }
}
