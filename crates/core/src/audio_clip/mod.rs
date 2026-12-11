//! Per-clip audio settings: fades, crossfades, time stretch and pitch shift.

mod config;
mod fade;
mod types;

pub use config::*;
pub use fade::*;
pub use types::*;

#[cfg(test)]
mod tests;
