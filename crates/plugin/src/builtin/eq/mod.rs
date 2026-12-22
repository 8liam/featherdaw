//! A seven-band parametric equaliser with selectable band types and slopes,
//! and a live spectrum behind its response curve.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod eq;
mod response;

#[cfg(test)]
mod tests;

pub use config::EQ_ID;
pub(super) use eq::{factory, rack_factory};
pub(super) use response::response_curve;
