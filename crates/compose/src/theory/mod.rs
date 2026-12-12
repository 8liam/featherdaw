//! Note names, scales, transposition and quantizing.

mod config;
mod pitch;
mod scale;
mod types;

pub use pitch::*;
pub use scale::*;
pub use types::*;

#[cfg(test)]
mod tests;
