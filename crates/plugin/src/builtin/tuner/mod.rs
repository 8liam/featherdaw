//! A tuner: passes audio through untouched and reports the pitch it hears
//! to its editor.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod tuner;

#[cfg(test)]
mod tests;

pub use config::TUNER_ID;
pub(super) use layout::layout;
pub(super) use tuner::factory;
pub use tuner::note_name;
