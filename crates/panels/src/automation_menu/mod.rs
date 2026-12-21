//! The "Create automation clip" and "Link to controller" entries shared by
//! every automatable control.

mod config;

use studio_core::AutomationTarget;
use studio_core::LinkTarget;
use studio_state::create_automation_clip;
use studio_ui::ContextAction;

pub(crate) use config::*;

/// A right-click menu entry that automates `target`.
pub(crate) fn automation_action(label: &'static str, target: AutomationTarget) -> ContextAction {
    ContextAction::new(label, move |_, cx| {
        create_automation_clip(target, cx);
    })
}

/// A right-click menu entry that opens "Link to controller" for `target`,
/// as FL's: the dialog links the next moved MIDI control.
pub(crate) fn link_action(target: impl Into<LinkTarget>) -> ContextAction {
    let target = target.into();
    ContextAction::new(LINK_CONTROLLER, move |window, cx| {
        crate::link_dialog::open_link(target, window, cx);
    })
}
