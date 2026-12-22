//! Filament: an additive and resynthesis instrument. Each voice plays up to
//! 512 partials read from a partial map: a generated sound, or an audio file
//! or picture turned into one. The key, the scan through time, the formants
//! and the balance of partials and noise all move on their own, and spectral
//! tools shape the partials before an inverse FFT makes them sound.

mod analysis;
#[cfg(test)]
mod bank;
mod config;
#[allow(clippy::module_inception)]
mod filament;
mod file;
mod layout;
mod map;
mod maths;
mod params;
mod patch;
mod picture;
mod sources;
mod spectrum;
#[cfg(test)]
mod tests;
mod voice;

pub use config::{FILAMENT_ID, PICTURE_EXTENSIONS};
pub(super) use filament::factory;
pub use file::{
    analyze_resynthesis, check_resynthesis, is_picture, resynthesis_file, resynthesis_pending,
    set_resynthesis,
};
pub(super) use layout::layout;
