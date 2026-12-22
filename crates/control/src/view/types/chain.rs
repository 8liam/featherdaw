//! A Weave chain as clients read it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::{MacroCurveSpec, PortSpec};

/// Nodes, cables and macros of a chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainView {
    /// Node 0 is the input, node 1 the output.
    pub nodes: Vec<ChainNodeView>,
    /// Connections. Those into one input add up.
    pub cables: Vec<ChainCableView>,
    /// The eight macros; macro N is parameter N - 1 of the owner.
    pub macros: Vec<ChainMacroView>,
}

/// One node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainNodeView {
    /// Id for `edit_chain`.
    pub id: u32,
    /// Place in the editor, across and down.
    pub at: [f32; 2],
    /// What it does.
    #[serde(flatten)]
    pub kind: ChainNodeKind,
}

/// What a node does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum ChainNodeKind {
    /// What the chain receives.
    Input,
    /// What the chain plays.
    Output,
    /// A plugin.
    Plugin {
        /// Processor id.
        processor: String,
        /// The plugin is not installed or did not start.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        missing: bool,
        /// Whether it runs.
        enabled: bool,
        /// Wet share, 0 to 1.
        mix: f32,
        /// Parameters that were set or that a macro holds; the others are
        /// at their default.
        params: Vec<ChainParamView>,
    },
    /// A note filter.
    Keys {
        /// Lowest key that passes.
        low: u8,
        /// Highest key that passes.
        high: u8,
        /// Semitones added.
        transpose: i8,
    },
}

/// A parameter of a plugin in a chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainParamView {
    /// Parameter id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Saved value. A macro that holds the parameter overrides it.
    pub value: f64,
}

/// A cable.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainCableView {
    /// Node the signal leaves.
    pub from: u32,
    /// Output it leaves by.
    pub from_port: PortSpec,
    /// Node it enters.
    pub to: u32,
    /// Input it enters by.
    pub to_port: PortSpec,
    /// Gain in decibels.
    pub gain_db: f32,
}

/// A macro knob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainMacroView {
    /// 1 to 8.
    #[serde(rename = "macro")]
    pub number: u8,
    /// Name, empty when it has none.
    pub name: String,
    /// Position, 0 to 1.
    pub value: f64,
    /// What it moves.
    pub links: Vec<ChainLinkView>,
}

/// A parameter a macro holds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChainLinkView {
    /// The plugin's node.
    pub node: u32,
    /// Parameter id.
    pub param: u32,
    /// Knob position with the macro at 0.
    pub min: f64,
    /// Knob position with the macro at 1.
    pub max: f64,
    /// How it travels between them.
    pub curve: MacroCurveSpec,
}
