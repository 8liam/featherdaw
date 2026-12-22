//! Presets: a processor config plus a name, as a small versioned JSON file,
//! and the factory presets that ship with the app.

mod atlas;
mod bank;
mod bellwood;
mod character;
mod config;
mod drawbar;
mod factory;
mod filament;
mod format;
mod fx_pack;
mod genre_pack;
#[cfg(test)]
mod genre_pack_tests;
mod grain;
mod hexfm;
mod motion_pack;
mod palette;
mod prism;
mod prism_bass;
mod prism_jerk;
#[cfg(test)]
mod prism_jerk_tests;
mod prism_rage;
mod randomize;
#[cfg(test)]
mod randomize_tests;
mod reverb_pack;
mod slackline;
mod stack;
mod stepbass;
mod strand;
mod stutter;
mod tags;
#[cfg(test)]
mod tests;
mod thump;
mod tines;
mod types;
mod underground;
mod vocal_pack;
mod vocoder;
mod wavetable;
mod weave;
mod xenology;

pub use config::PRESET_VERSION;
pub use factory::{
    FactoryPreset, build_factory_preset, builtin_name, builtin_params, factory_entries,
    factory_presets, find_factory_preset,
};
pub use format::clean_tags;
pub use palette::*;
pub use randomize::{RandomAmount, is_level_param, randomize_state};
pub use tags::factory_tags;
pub use types::*;
