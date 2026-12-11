//! The single way a project changes.

mod apply;
mod build;
mod types;

pub use apply::apply;
pub use build::*;
pub use types::*;

#[cfg(test)]
mod tests;
