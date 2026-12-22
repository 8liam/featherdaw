//! What is selected and dragged in the graph.

use gpui::component::input::InputState;
use gpui::{Entity, SharedString, Subscription};
use studio_plugin::chain::{CableEnds, NodeId, Port};

/// A place in the graph, across and down in pixels.
pub(super) type At = [f32; 2];

/// Selection, drag and rename state of the graph editor.
#[derive(Default)]
pub(in crate::param_editor) struct WeaveView {
    pub(super) selected: Selected,
    pub(super) drag: Option<Drag>,
    pub(super) rename: Option<Rename>,
}

/// What the row under the graph shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Selected {
    #[default]
    Nothing,
    Node(NodeId),
    Cable(CableEnds),
    /// A macro, counted from 0.
    Macro(usize),
}

/// One end of a cable on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Socket {
    pub node: NodeId,
    pub port: Port,
    /// Signals leave here rather than enter.
    pub output: bool,
}

/// What the pointer holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Drag {
    /// A node, with where on it the press was and where it is now.
    Node { id: NodeId, grab: At, at: At },
    /// The loose end of a new cable.
    Cable { from: Socket, at: At },
}

/// What lies under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hit {
    Socket(Socket),
    Node(NodeId),
    Cable(CableEnds),
}

/// The name field of the selected macro.
pub(super) struct Rename {
    pub knob: usize,
    pub input: Entity<InputState>,
    /// The name last read or saved, so leaving the field unchanged saves
    /// nothing.
    pub known: SharedString,
    pub _subscription: Subscription,
}
