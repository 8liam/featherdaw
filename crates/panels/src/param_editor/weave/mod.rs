//! The graph editor of Weave and Weave Synth: nodes to drag, cables to run
//! between their ports, and the macros with what they move.

mod canvas;
mod config;
mod edits;
mod geometry;
mod inspector;
#[cfg(test)]
mod tests;
mod types;
mod view;

pub(super) use edits::{link_param, unlink_param};
pub(super) use types::WeaveView;
