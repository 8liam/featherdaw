//! Processor kinds, their factories and the UI-thread controller.

mod controller;
mod lists;
#[allow(clippy::module_inception)]
mod registry;
mod types;

#[cfg(test)]
mod tests;

pub use controller::ParamController;
pub use types::*;
