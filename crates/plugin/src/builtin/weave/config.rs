//! Ids, parameters and engine limits of Weave.

use crate::chain::config::MACRO_COUNT;

/// Weave on a mixer track.
pub const WEAVE_ID: &str = "openstudio.weave";
/// Weave on an instrument channel.
pub const WEAVE_SYNTH_ID: &str = "openstudio.weave_synth";
pub(super) const WEAVE_NAME: &str = "Weave";
pub(super) const WEAVE_SYNTH_NAME: &str = "Weave Synth";

/// The macros take parameter ids 0 to 7.
pub(super) const OUTPUT: u32 = MACRO_COUNT as u32;
/// Dry against wet for the whole chain; effects only.
pub(super) const MIX: u32 = OUTPUT + 1;
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const OUTPUT_RANGE_DB: (f64, f64) = (-60.0, 12.0);

/// Longest delay that lines up parallel paths, in frames. The engine caps
/// its own compensation at the same length.
pub(super) const MAX_ALIGN_FRAMES: usize = 16_384;
/// Length of a gain change, in seconds.
pub(super) const RAMP_SECONDS: f64 = 0.01;
/// Changes that wait for the audio thread.
pub(super) const MESSAGE_CAPACITY: usize = 1_024;
/// Replaced graphs that wait to be dropped on the UI thread.
pub(super) const GARBAGE_CAPACITY: usize = 16;
/// Events one node holds back while it waits for a latent path.
pub(super) const QUEUE_CAPACITY: usize = 1_024;
/// What nodes are created for before the host says its rate.
pub(super) const DEFAULT_RATE: u32 = 48_000;
pub(super) const DEFAULT_BLOCK: usize = 512;

/// Macros in one row of the editor.
pub(super) const MACROS_PER_ROW: usize = 4;
