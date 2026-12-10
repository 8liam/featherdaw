//! Toolbar buttons: action buttons, faded placeholders and the record button.

use gpui::component::tooltip::Tooltip;
use gpui::{
    Action, App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use studio_state::actions::ToggleRecord;
use studio_ui::{FlGlyph, FlIcon, ToolButton, theme};

use super::config::{
    ButtonSpec, RECORD_BEVEL, RECORD_CORNER, RECORD_GLYPH, RECORD_HINT, RECORD_ID, RECORD_SIZE,
    UNAVAILABLE, UNAVAILABLE_OPACITY,
};

/// A face button that dispatches `action`.
pub(crate) fn action_button(
    spec: ButtonSpec,
    active: bool,
    action: impl Action + Clone + 'static,
) -> ToolButton {
    let (id, icon, label) = spec;
    ToolButton::new(id, icon, active)
        .tooltip(label.into())
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// A faded, inert button for a feature openstudio lacks.
pub(crate) fn unavailable(spec: ButtonSpec) -> impl IntoElement {
    let (id, icon, label) = spec;
    div()
        .flex_shrink_0()
        .opacity(UNAVAILABLE_OPACITY)
        .child(ToolButton::new(id, icon, false).tooltip(unavailable_hint(label)))
}

/// `label: Not available yet`.
pub(crate) fn unavailable_hint(label: &str) -> SharedString {
    format!("{label}: {UNAVAILABLE}").into()
}

/// Red dot on a tool face. Lit orange while armed.
pub(crate) fn record_button(armed: bool, cx: &App) -> impl IntoElement {
    let colors = theme(cx).colors;
    let (face, bevel) = if armed {
        (colors.accent, colors.accent)
    } else {
        (colors.tool_face, colors.tool_bevel)
    };
    div()
        .id(RECORD_ID)
        .flex_shrink_0()
        .size(px(RECORD_SIZE))
        .rounded(px(RECORD_CORNER))
        .border_t(px(RECORD_BEVEL))
        .border_color(bevel)
        .bg(face)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(
            FlGlyph::new(FlIcon::Record)
                .size(px(RECORD_GLYPH))
                .color(colors.record),
        )
        .tooltip(|window, cx| Tooltip::new(RECORD_HINT).build(window, cx))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRecord), cx))
}
