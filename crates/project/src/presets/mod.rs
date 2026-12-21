//! Preset files: reading, writing and listing the ones for a processor.

mod config;
mod files;
#[cfg(test)]
mod tests;
mod types;
mod user;

pub use files::{list_presets, list_user_presets, load_preset, save_preset, user_preset_path};
pub use types::{PresetEntry, PresetSource};
pub use user::{
    check_preset_name, delete_user_preset, factory_preset_key, load_favourites, preset_key,
    rename_user_preset, save_user_preset, set_favourite,
};
