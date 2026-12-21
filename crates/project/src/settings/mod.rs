//! App settings.

#[allow(clippy::module_inception)]
pub(crate) mod settings;

pub use settings::{load_settings, save_settings, update_settings};
