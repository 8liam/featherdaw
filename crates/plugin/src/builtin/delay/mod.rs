//! A stereo feedback delay.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod delay;

#[cfg(test)]
mod tests;

pub use config::DELAY_ID;
pub(super) use delay::{factory, metered_factory};

/// Parameter ids other built-ins drive.
pub(super) mod ids {
    pub(in crate::builtin) use super::config::{FEEDBACK, MIX, TIME};
}
