//! HintBar types.

use gpui::{FocusHandle, SharedString};

/// The hint panel in the toolbar.
pub struct HintBar {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) hint: SharedString,
}
