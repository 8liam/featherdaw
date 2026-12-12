//! Automation clips: targets, envelopes and their evaluation.

mod envelope;
mod record;
mod scale;
mod types;

pub use envelope::*;
pub use record::*;
pub use scale::*;
pub use types::*;

#[cfg(test)]
mod tests;
