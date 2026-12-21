//! De-esser: turns down sibilance found by a high-passed detector, either in
//! the band above the frequency (Split) or across the whole signal (Wide).

mod config;
#[allow(clippy::module_inception)]
mod deesser;
mod layout;

#[cfg(test)]
mod tests;

pub use config::DEESSER_ID;
pub(super) use deesser::factory;
pub(super) use layout::layout;
