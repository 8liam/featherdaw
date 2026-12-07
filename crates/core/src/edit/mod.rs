//! The single way a project changes.

mod apply;
mod types;

pub use apply::apply;
pub use types::*;

#[cfg(test)]
mod tests;
