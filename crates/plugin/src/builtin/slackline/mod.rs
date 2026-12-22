//! Slackline: a time and a volume envelope over one tempo-synced cycle, for
//! half-time, tape stops, stutters, scratches, gates and pumps. The time
//! envelope moves a read head through a record buffer of up to four bars.
//! Each envelope has its own bank of 36 slots, which parameters, automation
//! and MIDI notes switch without clicks.
//!
//! Reelcut (`stutter`) is its smaller relative and stays apart: it saves one
//! Pattern choice of sixteen, which automation stores as a share of the
//! range, so more slots there would move every saved switch.

mod bank;
mod config;
mod controller;
mod curve;
mod edit;
mod factory_curves;
mod history;
mod layout;
mod shared;
#[allow(clippy::module_inception)]
mod slackline;

#[cfg(test)]
mod tests;

pub use bank::{Lane, SlacklineBank};
pub use config::{MAX_POINTS, MIN_POINTS, SLACKLINE_ID, SLOT_COUNT};
pub(super) use controller::factory;
pub use curve::{Curve, CurvePoint, curve_problem};
pub use edit::{add_point, bend_segment, move_point, remove_point, snap};
pub(super) use layout::layout;
/// The parameters that pick each envelope's slot, for the slot banks.
pub const TIME_SLOT_PARAM: u32 = config::TIME_SLOT;
pub const VOLUME_SLOT_PARAM: u32 = config::VOLUME_SLOT;
