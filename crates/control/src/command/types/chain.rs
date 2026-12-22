//! The changes `Command::EditChain` makes to a Weave chain.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::{MacroCurveSpec, PortSpec};

// Doc comments end up in the tool schema, so fields that explain themselves
// have a plain comment.

/// One change to a chain. Node 0 is the input, node 1 the output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChainOp {
    /// Add a plugin, not wired yet. Give processor, preset or both.
    Add {
        /// Id from list_processors.
        #[serde(default)]
        processor: Option<String>,
        /// Factory preset id.
        #[serde(default)]
        preset: Option<String>,
        /// Free id to give it, 2 or higher; omitted picks the lowest.
        #[serde(default)]
        node: Option<u32>,
    },
    /// Add a note filter, or change node's.
    Keys {
        // Existing or free id.
        #[serde(default)]
        node: Option<u32>,
        // Lowest key that passes.
        #[serde(default)]
        low: u8,
        // Highest key that passes.
        #[serde(default = "top_key")]
        high: u8,
        /// Semitones, -48 to 48.
        #[serde(default)]
        transpose: i8,
    },
    /// Remove a node with its cables and links.
    Remove {
        // The node.
        node: u32,
    },
    /// Run a cable or set its gain. Ports default to audio, or notes when
    /// the other end or a keys node says so.
    Connect {
        // Node the signal leaves.
        from: u32,
        // Node it enters.
        to: u32,
        // Output it leaves by.
        #[serde(default)]
        from_port: Option<PortSpec>,
        // Input it enters by.
        #[serde(default)]
        to_port: Option<PortSpec>,
        /// -60 (silent) to 12.
        #[serde(default)]
        gain_db: f32,
    },
    /// Remove a cable.
    Disconnect {
        // Node the signal leaves.
        from: u32,
        // Node it enters.
        to: u32,
        // Output it leaves by.
        #[serde(default)]
        from_port: Option<PortSpec>,
        // Input it enters by.
        #[serde(default)]
        to_port: Option<PortSpec>,
    },
    /// Change a plugin's wet share (0 to 1) or switch, or a node's place.
    Set {
        // The node.
        node: u32,
        // Wet share.
        #[serde(default)]
        mix: Option<f32>,
        // Off passes audio.
        #[serde(default)]
        enabled: Option<bool>,
        /// Pixels across and down in the editor.
        #[serde(default)]
        at: Option<[f32; 2]>,
    },
    /// Set a plugin's parameter; no value resets it.
    Param {
        // The plugin's node.
        node: u32,
        // Parameter id.
        param: u32,
        // Plain units.
        #[serde(default)]
        value: Option<f64>,
    },
    /// Let a macro hold a parameter from min to max, as knob positions 0 to
    /// 1; min above max runs backwards.
    Map {
        /// 1 to 8.
        #[serde(rename = "macro")]
        number: u8,
        // The plugin's node.
        node: u32,
        // Parameter id.
        param: u32,
        // Position with the macro at 0.
        #[serde(default)]
        min: f64,
        // Position with the macro at 1.
        #[serde(default = "full_travel")]
        max: f64,
        // How it travels between them.
        #[serde(default)]
        curve: MacroCurveSpec,
    },
    /// Free a parameter from its macro.
    Unmap {
        // The macro, 1 to 8.
        #[serde(rename = "macro")]
        number: u8,
        // The plugin's node.
        node: u32,
        // Parameter id.
        param: u32,
    },
    /// Name a macro, 16 characters at most.
    Name {
        // The macro, 1 to 8.
        #[serde(rename = "macro")]
        number: u8,
        // Empty shows its number.
        name: String,
    },
}

fn top_key() -> u8 {
    studio_plugin::config::MIDI_KEY_MAX
}

fn full_travel() -> f64 {
    1.0
}
