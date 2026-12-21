//! Editor layouts: how a processor's parameters are grouped into tabs,
//! sections and rows, and which control shows each one. Plain data for the
//! UI crates; this crate draws nothing.

mod auto;
mod config;
mod curve;
mod resolve;
mod spec;
mod types;

#[cfg(test)]
mod tests;

pub use auto::auto_layout;
pub use curve::{
    envelope_curve, response_curve, response_hz, response_x, shape_curve, tap_points,
    transfer_curve,
};
pub use resolve::{LayoutIssue, default_widget, resolve};
pub use spec::*;
pub use types::*;
