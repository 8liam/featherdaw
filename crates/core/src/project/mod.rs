//! The saved project model.

mod curve;
mod defaults;
mod link;
mod mpe;
mod panels;
mod performance;
mod pitch;
mod query;
mod routing;
mod takes;
mod types;
mod voice;

pub use curve::{CurvePoint, NoteCurves, curve_from_samples, curve_range, curve_value};
pub use link::*;
pub use mpe::*;
pub use panels::*;
pub use performance::*;
pub use pitch::*;
pub use takes::*;
pub use types::*;
pub use voice::*;

#[cfg(test)]
mod tests;
