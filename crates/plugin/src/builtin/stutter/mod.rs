//! Reelcut: a tempo-synced time and volume sequencer for stutters, tape
//! stops, half-time and gates. Each of sixteen patterns holds a volume
//! curve and a time curve over one cycle; the time curve reads a history
//! buffer of up to one bar, so a pattern can repeat, slow, stop or reverse
//! what came in. The patterns live in the blob; the Pattern parameter
//! switches between them, so automation can change patterns, and MIDI notes
//! routed to the slot switch them on their exact frame, like FL's Gross Beat.

mod layout;
pub(super) use layout::layout;
mod config;
mod patterns;
#[allow(clippy::module_inception)]
mod stutter;

#[cfg(test)]
mod tests;

pub use config::{MAX_POINTS, MIN_POINTS, PATTERN_COUNT, STUTTER_ID};
pub use patterns::{CurvePoint, StutterPattern, StutterPatterns, curve_problem};
pub(super) use stutter::factory;
