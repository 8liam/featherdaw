//! Rotary: a rotating speaker cabinet with a horn and a drum, made to pair
//! with the drawbar organ but usable on any source.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod rotary;

#[cfg(test)]
mod tests;

pub use config::ROTARY_ID;
pub(super) use layout::layout;
pub(super) use rotary::factory;
