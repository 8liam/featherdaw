//! Live display data from visualizer effects: a lock-free tap the audio
//! thread writes and the UI reads, and the spectrum analysis the UI runs
//! on what it reads.

mod config;
mod spectrum;
mod tap;

pub use config::*;
pub use spectrum::SpectrumAnalyzer;
pub use tap::{Levels, VisualTap};

#[cfg(test)]
mod tests;
