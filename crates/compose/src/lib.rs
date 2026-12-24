//! Deterministic music theory and arrangement helpers for building songs.
//!
//! Every function is pure: random choices come from a caller-supplied seed.
//! Inputs and outputs derive serde and `JsonSchema` so they map to tool JSON.

pub mod chord;
pub mod config;
pub mod critique;
pub mod error;
pub mod feel;
pub mod genre;
pub mod groove;
pub mod melody;
pub mod note;
pub mod rng;
pub mod structure;
pub mod theory;

pub use chord::*;
pub use config::*;
pub use critique::*;
pub use error::*;
pub use feel::*;
pub use genre::*;
pub use groove::*;
pub use melody::*;
pub use note::*;
pub use rng::*;
pub use structure::*;
pub use theory::*;

#[cfg(test)]
mod tests;
