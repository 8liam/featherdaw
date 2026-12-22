//! Grit: a clipper and saturator that hears transients. Hits get their
//! own drive (less to keep the punch, more to slam them), the body gets the
//! main drive, and a ceiling caps both.

mod config;
#[allow(clippy::module_inception)]
mod grit;
mod layout;

#[cfg(test)]
mod tests;

pub use config::GRIT_ID;
pub(super) use grit::factory;
pub(super) use layout::layout;
