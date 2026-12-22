//! Parameter editor state.

use gpui::{SharedString, Subscription, Task};
use studio_core::ProcessorKey;
use studio_plugin::layout::ParamLayout;

use crate::presets::LoadedPreset;

/// The editor of one instrument or effect: a wrapper bar, then its
/// parameters laid out in tabs and sections.
pub struct ParamEditor {
    pub(crate) key: ProcessorKey,
    /// Title of the plugin's own editor window.
    pub(crate) title: SharedString,
    /// The last preset loaded or saved here, for the arrows and the menu label.
    pub(crate) current: Option<LoadedPreset>,
    /// The open tab of the layout.
    pub(crate) tab: usize,
    /// The layout, built once the parameter list is known, with the
    /// parameter count it was built for.
    pub(crate) layout: Option<(usize, ParamLayout)>,
    /// Buffers of the live display, for visualizer effects.
    pub(crate) visual: Option<Box<super::visual_view::VisualState>>,
    /// The open page and source tab of Prism's own editor.
    pub(crate) prism: super::prism::PrismState,
    /// The selected band and node drag of Tideline's own editor.
    pub(crate) tideline: super::tideline::TidelineState,
    pub(crate) _subscriptions: [Subscription; 2],
    /// The pending repaint while a live readout is shown.
    pub(crate) refresh: Option<Task<()>>,
    /// Repaints while the open tab shows a live analyzer.
    pub(crate) analyzer_refresh: Option<Task<()>>,
}
