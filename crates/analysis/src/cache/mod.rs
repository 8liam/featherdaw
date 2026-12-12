//! Analysis results cached on disk as JSON, and folder batches.

mod batch;
mod store;
mod types;

pub use batch::analyze_folder;
pub use types::AnalysisCache;
