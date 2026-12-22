//! Limits and defaults of a processor chain.

/// Macro knobs of a chain.
pub const MACRO_COUNT: usize = 8;
/// Most nodes in one chain, the input and output included.
pub const MAX_CHAIN_NODES: usize = 32;
/// Most cables in one chain.
pub const MAX_CHAIN_CABLES: usize = 96;
/// Most parameters the macros of one chain move together.
pub const MAX_CHAIN_LINKS: usize = 64;
/// Most characters of a macro name.
pub const MAX_MACRO_NAME_CHARS: usize = 16;
/// Lowest cable gain in decibels. A cable at the bottom is silent.
pub const CABLE_GAIN_MIN_DB: f32 = -60.0;
/// Highest cable gain in decibels.
pub const CABLE_GAIN_MAX_DB: f32 = 12.0;
/// Furthest a node sits from the corner of the graph, across and down.
pub const NODE_POSITION_MAX: [f32; 2] = [1_600.0, 900.0];
/// Largest transposition of a note filter, in semitones each way.
pub const KEYS_TRANSPOSE_MAX: i8 = 48;
/// Steps a linked range is measured in.
pub(super) const LINK_RANGE_STEPS: f64 = 1_000_000.0;

/// Where a new chain puts its nodes.
pub(super) const INPUT_AT: [f32; 2] = [24.0, 120.0];
pub(super) const MIDDLE_AT: [f32; 2] = [260.0, 120.0];
/// Steps and rows of the grid new nodes are placed on.
pub(super) const PLACE_STEP: [f32; 2] = [170.0, 96.0];
pub(super) const PLACE_ROWS: usize = 4;
pub(super) const OUTPUT_AT: [f32; 2] = [500.0, 120.0];
