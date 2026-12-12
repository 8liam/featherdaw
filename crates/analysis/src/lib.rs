//! Offline audio analysis: levels, tempo, key and sample class, with a disk cache.
//!
//! Every estimate is a heuristic meant to help pick and order samples. See
//! the doc comment of each function in `features` for its method and limits.

mod analyze;
mod cache;
pub mod config;
mod error;
pub mod features;
pub mod slices;
pub mod song;
mod types;

pub use analyze::{analyze_buffer, analyze_file, analyze_samples};
pub use cache::{AnalysisCache, analyze_folder};
pub use error::AnalysisError;
pub use types::*;
