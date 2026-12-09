//! Parameter editor state.

use gpui::{SharedString, Subscription};
use studio_core::ProcessorKey;

use crate::presets::LoadedPreset;

/// Knobs for every parameter of one instrument or effect.
pub struct ParamEditor {
    pub(crate) key: ProcessorKey,
    /// Title of the plugin's own editor window.
    pub(crate) title: SharedString,
    /// The last preset loaded or saved here, for the arrows and the menu label.
    pub(crate) current: Option<LoadedPreset>,
    pub(crate) _subscriptions: [Subscription; 2],
}
