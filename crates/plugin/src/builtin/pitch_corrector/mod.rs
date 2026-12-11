//! A realtime pitch corrector: it hears the pitch of a monophonic input and
//! pulls it to the nearest note of a key and scale.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod pitch_corrector;

#[cfg(test)]
mod tests;

pub use config::PITCH_CORRECTOR_ID;
pub(super) use layout::layout;
pub(super) use pitch_corrector::factory;
