//! Musical time.

mod convert;
mod tempo_map;
mod types;

pub use convert::*;
pub use tempo_map::TempoMap;
pub use types::*;

#[cfg(test)]
mod tests;
