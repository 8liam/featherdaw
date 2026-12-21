//! Plate: a dense, bright plate reverb on a figure-8 tank of two
//! cross-fed halves (Dattorro's topology), with predelay, decay, damping,
//! modulation and width.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod plate;

#[cfg(test)]
mod tests;

pub use config::PLATE_ID;
pub(super) use layout::layout;
pub(super) use plate::factory;
