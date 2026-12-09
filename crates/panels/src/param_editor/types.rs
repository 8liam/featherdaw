//! Parameter editor state.

use gpui::{SharedString, Subscription};
use studio_core::ProcessorKey;

/// Knobs for every parameter of one instrument or effect.
pub struct ParamEditor {
    pub(crate) key: ProcessorKey,
    /// Title of the plugin's own editor window.
    pub(crate) title: SharedString,
    pub(crate) _subscriptions: [Subscription; 2],
}
