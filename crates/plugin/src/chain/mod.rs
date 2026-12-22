//! Processor chains: a graph of processors saved inside one processor's
//! state, its macro knobs, and the checked changes the editor and the
//! control layer make to it. `builtin::weave` plays them.

pub mod config;
mod edit;
mod query;
mod types;

#[cfg(test)]
mod tests;

pub use types::*;
