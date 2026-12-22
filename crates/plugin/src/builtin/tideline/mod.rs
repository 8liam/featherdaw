//! Tideline: an eight-band dynamic equaliser. Every band has its own shape,
//! mid/side placement, level detector and key source, with a zero-latency
//! and a linear-phase path.

mod band;
mod config;
mod design;
mod detector;
mod layout;
mod linear;
mod meters;
mod svf;
#[allow(clippy::module_inception)]
mod tideline;
pub mod view;

#[cfg(test)]
mod tests;

pub use config::TIDELINE_ID;
pub(super) use layout::layout;
pub(super) use tideline::factory;
