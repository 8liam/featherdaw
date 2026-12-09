//! Preset files: reading, writing and listing the ones for a processor.

mod files;
#[cfg(test)]
mod tests;
mod types;

pub use files::{list_presets, load_preset, save_preset, user_preset_path};
pub use types::{PresetEntry, PresetSource};
