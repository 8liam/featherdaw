//! A transient shaper: separate gain for the attack and the sustain of each
//! sound, found by comparing fast and slow envelope followers.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod transient;

#[cfg(test)]
mod tests;

pub use config::TRANSIENT_ID;
pub(super) use transient::factory;
