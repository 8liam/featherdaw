//! A stereo tool: width, balance, polarity and mono bass.

mod config;
#[allow(clippy::module_inception)]
mod stereo;

#[cfg(test)]
mod tests;

pub use config::STEREO_ID;
pub(super) use stereo::factory;
