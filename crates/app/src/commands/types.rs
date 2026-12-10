//! Command catalog types.

use gpui::{Action, SharedString};

/// One command the palette can run.
#[derive(Debug)]
pub(crate) struct CommandInfo {
    /// What the command does, with its submenu path when it has one.
    pub(crate) label: SharedString,
    /// The menu it lives in, or the panel its key works in.
    pub(crate) area: SharedString,
    pub(crate) action: Box<dyn Action>,
    /// Every key bound to the action, already formatted.
    pub(crate) shortcut: Option<SharedString>,
    pub(crate) disabled: bool,
}

impl Clone for CommandInfo {
    fn clone(&self) -> Self {
        Self {
            label: self.label.clone(),
            area: self.area.clone(),
            action: self.action.boxed_clone(),
            shortcut: self.shortcut.clone(),
            disabled: self.disabled,
        }
    }
}

/// One line of the shortcuts sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShortcutRow {
    pub(crate) keys: SharedString,
    pub(crate) label: SharedString,
}

/// The shortcuts of one area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ShortcutGroup {
    pub(crate) area: SharedString,
    pub(crate) rows: Vec<ShortcutRow>,
}

/// Override of a generated label: action name, canonical key pattern and label.
pub(super) type LabelOverride = (&'static str, &'static str, &'static str);
