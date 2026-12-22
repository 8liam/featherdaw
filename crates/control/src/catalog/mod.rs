//! The processor catalog: kinds that can be added and their parameters.

#[allow(clippy::module_inception)]
mod catalog;
mod chain;
mod types;

pub use catalog::{check_processors, fill_current_points, query_catalog};
pub use types::CatalogQuery;
