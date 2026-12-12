//! Presets: a processor config plus a name, as a small versioned JSON file,
//! and the factory presets that ship with the app.

mod config;
mod factory;
mod format;
mod grain;
mod hexfm;
mod prism;
mod stack;
mod stepbass;
mod strand;
#[cfg(test)]
mod tests;
mod types;

pub use config::PRESET_VERSION;
pub use factory::{FactoryPreset, factory_presets};
pub use types::*;
