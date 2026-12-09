//! Processor kinds, their factories and the UI-thread controller.

mod controller;
#[allow(clippy::module_inception)]
mod registry;
mod types;

#[cfg(test)]
mod tests;

pub use controller::ParamController;
pub use types::*;
