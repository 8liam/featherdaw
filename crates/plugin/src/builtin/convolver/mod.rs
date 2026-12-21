//! A convolution reverb: partitioned FFT convolution with generated spaces
//! or an impulse file, plus pre-delay, stretch and dry/wet.

mod config;
#[allow(clippy::module_inception)]
mod convolver;
mod impulse;
mod layout;
mod partitioned;

#[cfg(test)]
mod tests;

pub use config::{CONVOLVER_ID, IMPULSE as CONVOLVER_IMPULSE_PARAM, IMPULSE_FILE, STRETCH_RANGE};
pub(super) use convolver::factory;
pub use impulse::ImpulseSettings;
pub(super) use layout::layout;
