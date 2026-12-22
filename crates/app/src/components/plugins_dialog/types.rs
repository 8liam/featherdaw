//! Plugins dialog state.

use gpui::Subscription;

/// Lists the plugin library and follows its scans.
pub(crate) struct PluginsView {
    pub(super) _subscriptions: [Subscription; 2],
}
