//! Doubler: two to four short, drifting copies of a voice spread across
//! the stereo field, like a part sung more than once.

mod config;
#[allow(clippy::module_inception)]
mod doubler;
mod layout;

#[cfg(test)]
mod tests;

pub use config::DOUBLER_ID;
pub(super) use doubler::factory;
pub(super) use layout::layout;
