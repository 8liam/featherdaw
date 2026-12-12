//! Genre feel: metric accents, dynamics, humanize defaults and part styles.

mod accent;
mod config;
mod types;

pub use accent::*;
pub use config::{SALT, STEPS_PER_BAR, STEPS_PER_BEAT, SUBTLE_TIMING_TICKS, SUBTLE_VELOCITY};
pub use types::*;

#[cfg(test)]
mod tests;
