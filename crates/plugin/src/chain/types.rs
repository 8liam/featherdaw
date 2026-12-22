//! A processor chain as projects and presets save it.

use serde::{Deserialize, Serialize};

use super::config::{CABLE_GAIN_MAX_DB, CABLE_GAIN_MIN_DB, MACRO_COUNT};
use crate::param::ParamId;
use crate::state::ProcessorConfig;

/// Identifies a node within one chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub u32);

impl NodeId {
    /// The node that hands out what the chain receives.
    pub const INPUT: Self = Self(0);
    /// The node that collects what the chain plays.
    pub const OUTPUT: Self = Self(1);

    /// Whether this is the input or the output, which every chain has.
    pub fn is_fixed(self) -> bool {
        self <= Self::OUTPUT
    }
}

/// What a cable carries at one of its ends.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Port {
    /// Stereo audio.
    #[default]
    Audio,
    /// The key signal: the track's sidechain on the input node, the
    /// sidechain input on a plugin.
    Sidechain,
    /// Note events and pitch bends.
    Notes,
}

/// What a node does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeKind {
    /// What the chain receives. Always node 0.
    Input,
    /// What the chain plays. Always node 1.
    Output,
    /// A built-in or hosted processor.
    Plugin {
        /// Which one, with its saved state.
        config: ProcessorConfig,
        /// A disabled plugin passes its input; a disabled instrument is silent.
        enabled: bool,
        /// Wet share, 0.0 to 1.0.
        mix: f32,
    },
    /// Passes the notes of a key range, transposed.
    Keys {
        /// Lowest key that passes.
        low: u8,
        /// Highest key that passes.
        high: u8,
        /// Semitones added to every key that passes.
        transpose: i8,
    },
}

/// One node of the graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainNode {
    /// Stable id.
    pub id: NodeId,
    /// Place in the graph editor, across and down.
    #[serde(default)]
    pub at: [f32; 2],
    /// What it does.
    #[serde(flatten)]
    pub kind: NodeKind,
}

/// The two ends of a cable, which identify it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CableEnds {
    /// Node the signal leaves.
    pub from: NodeId,
    /// Output it leaves by.
    #[serde(default)]
    pub from_port: Port,
    /// Node the signal enters.
    pub to: NodeId,
    /// Input it enters by.
    #[serde(default)]
    pub to_port: Port,
}

/// A connection between two nodes. Cables into the same input add up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    /// Where it runs.
    #[serde(flatten)]
    pub ends: CableEnds,
    /// Gain in decibels. Notes ignore it.
    #[serde(default)]
    pub gain_db: f32,
}

/// How a macro's travel spreads over a linked range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroCurve {
    /// Evenly.
    #[default]
    Linear,
    /// Little at first, then fast.
    SlowStart,
    /// Fast at first, then little.
    FastStart,
    /// Slow at both ends.
    Smooth,
}

/// One parameter a macro moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MacroLink {
    /// Macro index, 0 to 7.
    pub knob: u8,
    /// Plugin node that owns the parameter.
    pub node: NodeId,
    /// The parameter.
    pub param: ParamId,
    /// Knob position, 0 to 1, of the parameter with the macro at 0.
    pub min: f64,
    /// Knob position, 0 to 1, with the macro at 1. Below `min` it runs
    /// backwards.
    pub max: f64,
    /// How the macro travels between the two.
    #[serde(default)]
    pub curve: MacroCurve,
}

/// Nodes, cables and macros: the whole content of a chain processor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chain {
    /// The input, the output and everything between.
    pub nodes: Vec<ChainNode>,
    /// Connections, without cycles.
    #[serde(default)]
    pub cables: Vec<Cable>,
    /// Parameters the macros move.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<MacroLink>,
    /// Name of each macro; empty ones show their number.
    #[serde(default)]
    pub macro_names: [String; MACRO_COUNT],
}

/// Why a chain cannot be changed as asked.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ChainError {
    /// No node has this id.
    #[error("the chain has no node {}", .0.0)]
    UnknownNode(NodeId),
    /// A node with this id exists.
    #[error("the chain already has a node {}", .0.0)]
    DuplicateNode(NodeId),
    /// The input and output stay.
    #[error("the chain's input and output cannot be removed or replaced")]
    FixedNode,
    /// The change needs a plugin node.
    #[error("node {} is not a plugin", .0.0)]
    NotAPlugin(NodeId),
    /// The change needs a note filter.
    #[error("node {} is not a keys node", .0.0)]
    NotKeys(NodeId),
    /// A chain inside a chain.
    #[error("a chain cannot hold another chain")]
    Nested,
    /// Too many nodes, cables or links.
    #[error("a chain holds at most {limit} {what}")]
    Full {
        /// What there is no room for.
        what: &'static str,
        /// The limit.
        limit: usize,
    },
    /// The ports do not exist on those nodes or carry different signals.
    #[error("no cable runs from {from_port:?} of node {} to {to_port:?} of node {}", .from.0, .to.0)]
    BadPorts {
        /// Node the cable leaves.
        from: NodeId,
        /// Output it leaves by.
        from_port: Port,
        /// Node it enters.
        to: NodeId,
        /// Input it enters by.
        to_port: Port,
    },
    /// The cable would feed a node its own output.
    #[error("a cable from node {} to node {} would close a loop", .from.0, .to.0)]
    Cycle {
        /// Node the cable leaves.
        from: NodeId,
        /// Node it enters.
        to: NodeId,
    },
    /// No such cable.
    #[error("no such cable from node {} to node {}", .from.0, .to.0)]
    UnknownCable {
        /// Node the cable leaves.
        from: NodeId,
        /// Node it enters.
        to: NodeId,
    },
    /// Macros are numbered 1 to 8.
    #[error("macro {0} is outside 1 to {MACRO_COUNT}")]
    BadMacro(usize),
    /// The macro does not move that parameter.
    #[error("macro {knob} does not move parameter {param} of node {}", .node.0)]
    UnknownLink {
        /// Macro number, from 1.
        knob: usize,
        /// The node.
        node: NodeId,
        /// The parameter.
        param: u32,
    },
    /// Cable gain outside its range.
    #[error("cable gain {0} dB is outside {CABLE_GAIN_MIN_DB} to {CABLE_GAIN_MAX_DB}")]
    BadGain(f32),
    /// A share outside 0 to 1.
    #[error("{what} {value} is outside 0 to 1")]
    BadShare {
        /// What the value is for.
        what: &'static str,
        /// The value.
        value: f64,
    },
    /// Keys outside the keyboard or out of order, or too much transposition.
    #[error("keys {low} to {high} transposed by {transpose} are not a key range")]
    BadKeys {
        /// Lowest key.
        low: u8,
        /// Highest key.
        high: u8,
        /// Semitones.
        transpose: i8,
    },
}
