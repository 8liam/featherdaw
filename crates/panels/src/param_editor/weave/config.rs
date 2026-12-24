//! Sizes and labels of the graph editor.

/// Height of the visible part of the graph.
pub(super) const GRAPH_HEIGHT: f32 = 320.0;
/// Room right of and under the furthest node.
pub(super) const GRAPH_MARGIN: f32 = 24.0;
pub(super) const GRAPH_ID: &str = "weave-graph";
pub(super) const GRAPH_SCROLL_ID: &str = "weave-scroll";
/// Distance between the upright threads behind the graph.
pub(super) const THREAD_STEP: f32 = 28.0;
pub(super) const THREAD_WIDTH: f32 = 1.0;
pub(super) const THREAD_ALPHA: f32 = 0.35;

/// Width of a node, its title and one row of ports.
pub(super) const NODE_WIDTH: f32 = 132.0;
pub(super) const NODE_TITLE: f32 = 22.0;
pub(super) const PORT_ROW: f32 = 15.0;
pub(super) const NODE_FOOT: f32 = 4.0;
pub(super) const NODE_CORNER: f32 = 4.0;
pub(super) const NODE_PADDING: f32 = 8.0;
/// Width of the stripe that shows whether a plugin runs.
pub(super) const NODE_STRIPE: f32 = 3.0;
pub(super) const BYPASSED_ALPHA: f32 = 0.5;
/// Side of a port's square, and how far around it a press grabs.
pub(super) const PORT_SIZE: f32 = 8.0;
pub(super) const PORT_GRAB: f32 = 9.0;

/// Straight pieces a cable is drawn from.
pub(super) const CABLE_PIECES: usize = 24;
/// Least and most a cable leaves its port sideways before it bends.
pub(super) const CABLE_BEND: [f32; 2] = [24.0, 90.0];
/// Distance from a cable that still presses it.
pub(super) const CABLE_GRAB: f32 = 6.0;
/// Width of a silent cable, and what full gain adds.
pub(super) const CABLE_WIDTH: f32 = 1.0;
pub(super) const CABLE_GAIN_WIDTH: f32 = 2.5;
/// Width added to the selected cable.
pub(super) const CABLE_SELECTED_WIDTH: f32 = 1.5;

/// Height of the row that shows the selection.
pub(super) const INSPECTOR_HEIGHT: f32 = 58.0;
pub(super) const NAME_WIDTH: f32 = 130.0;
pub(super) const KNOB_GAP: f32 = 4.0;

pub(super) const ADD_ID: &str = "weave-add";
pub(super) const ADD: &str = "Add";
pub(super) const ADD_TOOLTIP: &str = "Add an instrument, an effect or a key filter";
pub(super) const ADD_INSTRUMENT: &str = "Instrument";
pub(super) const ADD_EFFECT: &str = "Effect";
pub(super) const ADD_KEYS: &str = "Key filter";
pub(super) const ADD_MENU_HEIGHT: f32 = 320.0;
pub(super) const INPUT_TITLE: &str = "In";
pub(super) const OUTPUT_TITLE: &str = "Out";
pub(super) const KEYS_TITLE: &str = "Key filter";
pub(super) const AUDIO_PORT: &str = "audio";
pub(super) const SIDECHAIN_PORT: &str = "key in";
pub(super) const NOTES_PORT: &str = "notes";
pub(super) const HINT: &str = "Drag between ports to run a cable. Double-click a plugin to open \
     it, Alt-click a node or cable to remove it. Right-click a knob inside a plugin to give it \
     to a macro.";

pub(super) const OPEN_ID: &str = "weave-open";
pub(super) const OPEN: &str = "Open";
pub(super) const OPEN_TOOLTIP: &str = "Open the plugin's editor";
pub(super) const BYPASS_ID: &str = "weave-bypass";
pub(super) const BYPASS: &str = "Bypass";
pub(super) const BYPASS_TOOLTIP: &str = "Pass the input through; an instrument falls silent";
pub(super) const REMOVE_ID: &str = "weave-remove";
pub(super) const REMOVE: &str = "Remove";
pub(super) const REMOVE_NODE_TOOLTIP: &str = "Remove this node with its cables";
pub(super) const REMOVE_CABLE_TOOLTIP: &str = "Remove this cable";
pub(super) const MIX_ID: &str = "weave-mix";
pub(super) const MIX: &str = "Mix";
pub(super) const GAIN_ID: &str = "weave-gain";
pub(super) const GAIN: &str = "Gain";
pub(super) const LOW_ID: &str = "weave-low";
pub(super) const LOW: &str = "Low key";
pub(super) const HIGH_ID: &str = "weave-high";
pub(super) const HIGH: &str = "High key";
pub(super) const TRANSPOSE_ID: &str = "weave-transpose";
pub(super) const TRANSPOSE: &str = "Transpose";
pub(super) const SEMITONES: &str = "st";

pub(super) const MACRO_ID: &str = "weave-macro";
pub(super) const MACRO_TOOLTIP: &str = "Name this macro and set the ranges it moves";
pub(super) const MACRO_NAME: &str = "Macro name";
pub(super) const NO_LINKS: &str = "Moves nothing yet. Open a plugin in the graph and right-click a \
     knob to map it.";
pub(super) const LINKS_ID: &str = "weave-links";
pub(super) const LINKS_HEIGHT: f32 = 150.0;
pub(super) const LINK_MIN_ID: &str = "weave-link-min";
pub(super) const LINK_MIN: &str = "From";
pub(super) const LINK_MAX_ID: &str = "weave-link-max";
pub(super) const LINK_MAX: &str = "To";
pub(super) const LINK_CURVE_ID: &str = "weave-link-curve";
pub(super) const LINK_CURVE_WIDTH: f32 = 96.0;
pub(super) const LINK_REMOVE_ID: &str = "weave-link-remove";
pub(super) const LINK_REMOVE: &str = "Unmap";
pub(super) const LINK_REMOVE_TOOLTIP: &str = "Free this parameter from the macro";
/// Between a node's name and its parameter's.
pub(super) const LINK_SEPARATOR: &str = ": ";

/// Undo labels.
pub(super) const ADD_NODE_EDIT: &str = "Add chain node";
pub(super) const REMOVE_NODE_EDIT: &str = "Remove chain node";
pub(super) const MOVE_NODE_EDIT: &str = "Move chain node";
pub(super) const CHANGE_NODE_EDIT: &str = "Change chain node";
pub(super) const CONNECT_EDIT: &str = "Connect cable";
pub(super) const DISCONNECT_EDIT: &str = "Remove cable";
pub(super) const GAIN_EDIT: &str = "Set cable gain";
pub(super) const MAP_EDIT: &str = "Map macro";
pub(super) const UNMAP_EDIT: &str = "Unmap macro";
pub(super) const NAME_EDIT: &str = "Rename macro";
pub(super) const OPEN_EDIT: &str = "Edit chain";
pub(super) const NOT_LINKED: &str = "No macro moves this parameter";

/// Text of a share as a percentage.
pub(super) fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}
