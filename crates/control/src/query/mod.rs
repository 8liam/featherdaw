//! Project reads.

mod config;
mod detail;
#[allow(clippy::module_inception)]
mod query;
mod snapshot;
mod stats;
mod types;

pub use query::query;
pub(crate) use snapshot::clip_summary;
pub use types::Query;

#[cfg(test)]
mod tests;
