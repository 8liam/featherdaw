//! PianoRoll types.

use gpui::FocusHandle;

/// The note editor.
pub struct PianoRoll {
    pub(crate) focus_handle: FocusHandle,
}
