//! The plugin picker (FL: F8): every instrument and effect in one dialog.
//! Clicking an instrument adds a channel that plays it; clicking an effect
//! adds it to the selected channel's mixer track.

mod component;
mod config;

pub use component::open;

#[cfg(test)]
mod tests;
