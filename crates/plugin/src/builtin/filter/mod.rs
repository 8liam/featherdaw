//! Up to four state-variable filters in series, each with an envelope and a
//! tempo-synced LFO on its cutoff, with drive and a dry/wet mix.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod filter;

#[cfg(test)]
mod tests;

pub use config::FILTER_ID;
pub(super) use filter::{analyzed_factory, factory};
