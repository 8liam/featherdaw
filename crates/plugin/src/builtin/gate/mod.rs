//! A noise gate with hysteresis, hold and optional lookahead.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod gate;

#[cfg(test)]
mod tests;

pub use config::GATE_ID;
pub(super) use gate::factory;
