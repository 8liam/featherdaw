//! The single way a project changes.

mod apply;
mod build;
mod chop;
mod notes;
mod replace;
mod types;
mod voice;

pub use apply::apply;
pub use build::*;
pub use chop::*;
pub use notes::*;
pub use replace::*;
pub use types::*;
pub use voice::*;

#[cfg(test)]
mod tests;
