//! Automation clips: targets, envelopes and their evaluation.

mod envelope;
mod scale;
mod types;

pub use envelope::*;
pub use scale::*;
pub use types::*;

#[cfg(test)]
mod tests;
