//! Analysis results cached on disk as JSON, and folder batches.

mod batch;
mod store;

pub use batch::analyze_folder;
pub use store::AnalysisCache;
