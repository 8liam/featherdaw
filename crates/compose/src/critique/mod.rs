//! Reads written notes the way an arranger would: what a part does in
//! rhythm and pitch, and where parts get in each other's way.

mod clash;
mod config;
mod read;
mod types;

pub use clash::*;
pub use read::*;
pub use types::*;

#[cfg(test)]
mod tests;
