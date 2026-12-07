//! HintBar types.

use gpui::{FocusHandle, SharedString};

/// The bottom hint line.
pub struct HintBar {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) hint: SharedString,
}
