//! Whole-song analysis for reference tracks: beat grid, key, sections,
//! chords, drum pattern, bass line and mix balance over time.

mod analyze;
mod bass;
mod beats;
pub mod config;
mod drums;
mod frames;
mod grid;
mod harmony;
mod mix;
mod sections;
mod stats;
#[cfg(test)]
mod tests;
mod types;

pub use analyze::{analyze_song, analyze_song_samples};
pub use types::*;
