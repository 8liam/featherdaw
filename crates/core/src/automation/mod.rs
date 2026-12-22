//! Automation clips: targets, envelopes and their evaluation.

mod envelope;
mod lfo;
mod record;
mod scale;
mod types;

pub use envelope::*;
pub use lfo::*;
pub use record::*;
pub use scale::*;
pub use types::*;

#[cfg(test)]
mod tests;
