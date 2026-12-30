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
    /// Height the page may take in a floating panel, which has the bar in
    /// its title bar. `None` in a window of its own.
    pub(crate) room: Option<f32>,
    /// Height of what stays in place over the page, as last drawn.
    pub(crate) top: f32,
    /// What the live displays showed at the last repaint for them.
    pub(crate) live: super::live_view::LiveView,
    /// The last preset loaded or saved here, for the arrows and the menu label.
    pub(crate) current: Option<LoadedPreset>,
    /// The preset browser under the wrapper bar, while it is open.
    pub(crate) browser: Option<super::preset_browser::PresetBrowser>,
    /// The A/B compare slots.
    pub(crate) ab: super::compare::Compare,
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
    /// Slicing settings and the marker under drag, for the Loop Slicer.
    pub(crate) slicer: super::slicer_view::SlicerView,
    /// The shown envelope, grid and drag of Slackline's curve editor.
    pub(crate) slackline: super::slackline_view::SlacklineView,
    /// Selection and drag of Weave's graph editor.
    pub(super) weave: super::weave::WeaveView,
    pub(crate) _subscriptions: [Subscription; 3],
    /// The pending repaint while a live readout is shown.
    pub(crate) refresh: Option<Task<()>>,
    /// Repaints while the open tab shows a live analyzer.
    pub(crate) analyzer_refresh: Option<Task<()>>,
}
