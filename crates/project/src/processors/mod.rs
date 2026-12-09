//! Processor instances: creating them from the project and keeping the
//! engine's copies in step with it.

mod host;
mod slots;
mod types;

#[cfg(test)]
mod tests;

pub use host::{compile_offline, compile_offline_hosted};
pub use types::*;
