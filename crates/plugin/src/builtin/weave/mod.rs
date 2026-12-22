//! Weave: a processor made of other processors. Nodes and cables form a
//! graph with parallel paths kept in time, and eight macros move any
//! parameter inside it.

mod align;
mod build;
mod config;
mod controller;
mod factory;
mod graph;
mod layout;
mod processor;

#[cfg(test)]
mod tests;

pub use config::{WEAVE_ID, WEAVE_SYNTH_ID};
pub use controller::{ChainController, chain_of, is_chain_host};
pub(super) use factory::{effect_factory, synth_factory};
pub(super) use layout::layout;
