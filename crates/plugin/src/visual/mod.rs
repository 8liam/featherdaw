//! Live display data: a lock-free tap the visualizer effects write, the
//! meter tap other effects write, and the spectrum analysis the UI runs on
//! what it reads.

mod config;
mod meter;
mod spectrum;
mod tap;

pub use config::*;
pub use meter::{MeterBlock, MeterReading, MeterTap};
pub use spectrum::SpectrumAnalyzer;
pub use tap::{Levels, VisualTap};

#[cfg(test)]
mod tests;
