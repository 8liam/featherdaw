//! Parameter editor state.

use gpui::Subscription;
use studio_core::ProcessorKey;

/// Knobs for every parameter of one instrument or effect.
pub struct ParamEditor {
    pub(crate) key: ProcessorKey,
    pub(crate) _subscriptions: [Subscription; 2],
}
