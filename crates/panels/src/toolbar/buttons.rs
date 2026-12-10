//! Toolbar buttons: action buttons, faded placeholders and the record button.

use gpui::{Action, App, SharedString};
use studio_state::actions::ToggleRecord;
use studio_ui::{FlIcon, ToolButton, theme};

use super::config::{ButtonSpec, RECORD_HINT, RECORD_ID, UNAVAILABLE};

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
pub(crate) fn unavailable(spec: ButtonSpec) -> ToolButton {
    let (id, icon, label) = spec;
    ToolButton::new(id, icon, false)
        .disabled(true)
        .tooltip(unavailable_hint(label))
}

/// `label: Not available yet`.
fn unavailable_hint(label: &str) -> SharedString {
    format!("{label}: {UNAVAILABLE}").into()
}

/// Red dot on a tool face. Lit orange while armed.
pub(crate) fn record_button(armed: bool, cx: &App) -> ToolButton {
    ToolButton::new(RECORD_ID, FlIcon::Record, armed)
        .glyph_color(theme(cx).colors.record)
        .tooltip(RECORD_HINT.into())
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleRecord), cx))
}
