//! Piano roll tools for `transform_notes`.
//!
//! The schema of these types is repeated in every tool that takes a
//! `Command`, so their meaning is documented in the `transform_notes` tool
//! description and `docs/mcp.md`, with plain comments here.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::Tick;

use crate::config::{
    DEFAULT_ARP_GATE_PERCENT, DEFAULT_NOTE_TOOL_GRID, DEFAULT_QUANTIZE_STRENGTH,
    DEFAULT_TOOL_OCTAVES,
};

/// A piano roll tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
#[allow(
    missing_docs,
    reason = "documented in the transform_notes tool description"
)]
pub enum NoteTool {
    Quantize {
        // Grid cell in ticks.
        #[serde(default = "default_grid")]
        #[schemars(with = "u64")]
        grid: Tick,
        #[serde(default)]
        parts: QuantizePartsSpec,
        // Percent of the way to the grid.
        #[serde(default = "default_strength")]
        #[schemars(range(max = 100))]
        strength: u8,
        // Percent of half a cell that odd grid lines move later.
        #[serde(default)]
        #[schemars(range(max = 100))]
        swing: u8,
    },
    // Largest random change either way; 0 leaves a property alone.
    Humanize {
        #[serde(default)]
        #[schemars(with = "u64")]
        timing: Tick,
        #[serde(default)]
        velocity: f32,
        #[serde(default)]
        pan: f32,
        // Cents.
        #[serde(default)]
        fine_pitch: f32,
        #[serde(default)]
        seed: u64,
    },
    Chop {
        // Piece lengths in ticks, cycled.
        #[schemars(with = "Vec<u64>")]
        lengths: Vec<Tick>,
    },
    Glue,
    Strum {
        // Delay of the last chord note, in ticks.
        #[schemars(with = "u64")]
        time: Tick,
        #[serde(default)]
        tension: f32,
        // Velocity change of the last note, as a share of its velocity.
        #[serde(default)]
        velocity: f32,
        #[serde(default)]
        direction: NoteDirectionSpec,
    },
    Arpeggiate {
        #[schemars(with = "u64")]
        step: Tick,
        // Note length in percent of step.
        #[serde(default = "default_gate")]
        #[schemars(range(min = 1, max = 100))]
        gate: u8,
        #[serde(default)]
        direction: NoteDirectionSpec,
        #[serde(default = "default_octaves")]
        #[schemars(range(min = 1, max = 4))]
        octaves: u8,
    },
    Legato,
    Flip {
        axis: FlipAxisSpec,
    },
    SnapToScale {
        // Pitch class, 0 is C.
        #[schemars(range(max = 11))]
        root: u8,
        scale: ScaleSpec,
    },
    Limit {
        // [lowest, highest].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        keys: Option<[u8; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        velocity: Option<[f32; 2]>,
    },
}

fn default_grid() -> Tick {
    Tick(DEFAULT_NOTE_TOOL_GRID)
}

fn default_strength() -> u8 {
    DEFAULT_QUANTIZE_STRENGTH
}

fn default_gate() -> u8 {
    DEFAULT_ARP_GATE_PERCENT
}

fn default_octaves() -> u8 {
    DEFAULT_TOOL_OCTAVES
}

/// Quantized times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum QuantizePartsSpec {
    #[default]
    Start,
    End,
    Length,
    StartEnd,
}

/// Chord key order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum NoteDirectionSpec {
    #[default]
    Up,
    Down,
    UpDown,
    DownUp,
}

/// Flip direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum FlipAxisSpec {
    Time,
    Pitch,
}

/// Scale type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum ScaleSpec {
    Chromatic,
    Major,
    Minor,
    Dorian,
    PentatonicMajor,
    PentatonicMinor,
    HarmonicMinor,
}

/// Note filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(
    missing_docs,
    reason = "documented in the transform_notes tool description"
)]
pub struct NoteFilterSpec {
    // [lowest, highest] key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<[u8; 2]>,
    // [lowest, highest] velocity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub velocity: Option<[f32; 2]>,
    // Odd or even starts among the notes the other fields keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parity: Option<ParitySpec>,
}

/// Odd or even starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum ParitySpec {
    Odd,
    Even,
}
