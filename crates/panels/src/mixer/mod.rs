//! The mixer.

pub mod actions;
mod component;
mod config;
mod effects;
mod header;
mod inputs;
mod sends;
pub(crate) mod strip;
mod types;

pub use actions::key_bindings;
pub use effects::effect_title;
pub use header::MixerHeader;
pub use types::*;

#[cfg(all(test, debug_assertions))]
mod tests;
