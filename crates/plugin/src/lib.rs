//! The processor API: instruments and effects, their parameters and saved
//! state, the registry of processor kinds, and the built-in processors.

pub mod builtin;
pub mod chain;
pub mod config;
mod error;
pub mod layout;
mod param;
mod preset;
mod processor;
mod registry;
mod state;
pub mod visual;

pub use error::PluginError;
pub use param::*;
pub use preset::*;
pub use processor::*;
pub use registry::*;
pub use state::*;
