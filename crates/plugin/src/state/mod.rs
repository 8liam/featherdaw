//! Saved processor identity and state.

mod blob;
#[allow(clippy::module_inception)]
mod state;
mod types;

#[cfg(test)]
mod tests;

pub use types::*;
