//! Toolbar buttons: action buttons, faded placeholders and the record button.

use gpui::{Action, App, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use studio_state::actions::ToggleRecord;

use studio_ui::{FlIcon, ToolButton, theme};

use super::config::{BUTTON_CORNER, ButtonSpec, RECORD_HINT, RECORD_ID, UNAVAILABLE};

/// A face button that dispatches `action`.
pub(crate) fn action_button(
    spec: ButtonSpec,
    active: bool,
    action: impl Action + Clone + 'static,
) -> ToolButton {
    let (id, icon, label) = spec;
    ToolButton::new(id, icon, active)
        .tip(label.into())
        .shortcut(std::rc::Rc::new(action.clone()))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

/// Gives a button its own raised face.
pub(crate) fn raised(button: impl IntoElement, cx: &App) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .rounded(px(BUTTON_CORNER))
        .bg(theme(cx).colors.tool_face)
        .child(button)
}

/// A faded, inert button for a feature FeatherDAW lacks.
pub(crate) fn unavailable(spec: ButtonSpec) -> ToolButton {
    let (id, icon, label) = spec;
    ToolButton::new(id, icon, false)
        .disabled(true)
        .tip(unavailable_hint(label))
}

/// `label: Not available yet`.
fn unavailable_hint(label: &str) -> SharedString {
    format!("{label}: {UNAVAILABLE}").into()
}

/// Red dot on a tool face. Lit orange while armed.
pub(crate) fn record_button(armed: bool, cx: &App) -> ToolButton {
    ToolButton::new(RECORD_ID, FlIcon::Record, armed)
        .glyph_color(theme(cx).colors.record)
        .tip(RECORD_HINT.into())
        .shortcut(std::rc::Rc::new(ToggleRecord))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRecord), cx))
}
