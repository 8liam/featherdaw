//! Tape and vinyl aging: wow and flutter with stereo wobble, tape
//! saturation, head bump and high roll-off by tape speed, hiss, and vinyl
//! crackle, dust, pops and rumble. One macro, Wear, ages all of it.

mod config;
#[allow(clippy::module_inception)]
mod dustdeck;
mod layout;
pub(super) use layout::layout;

#[cfg(test)]
mod tests;

pub use config::DUSTDECK_ID;
pub(super) use dustdeck::{factory, metered_factory};
