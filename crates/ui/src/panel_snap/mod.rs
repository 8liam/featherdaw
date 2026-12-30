//! Where a dragged panel lands: magnets, halves and quarters, and limits that
//! keep its title bar in reach. Plain rectangles in and out, no views.

mod config;
mod snap;
mod types;

#[cfg(test)]
mod tests;

pub use snap::{keep_in_reach, restored, snap};
pub use types::*;
