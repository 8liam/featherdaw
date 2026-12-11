//! Preset labels and messages.

use std::path::PathBuf;

pub(crate) const LOAD_PRESET: &str = "Load preset";
pub(crate) const ADD_PRESET: &str = "Add preset instrument";
pub(crate) const LOAD_SAMPLE: &str = "Load sample";
pub(crate) const REMOVED: &str = "That instrument or effect was removed.";
pub(crate) const EFFECT_NEEDS_SLOT: &str =
    "Open the effect's editor and load the preset there. It is not an instrument.";
pub(crate) const NOT_A_SAMPLER: &str = "Only the Sampler instrument plays a sample file.";
pub(crate) const NOT_AUDIO: &str = "That file is not a supported audio file.";
pub(crate) const LOAD_PATCH: &str = "Load Atlas patch";
pub(crate) const NOT_AN_ATLAS: &str = "Only the Atlas instrument plays SFZ and SF2 patches.";
pub(crate) const NOT_AN_ATLAS_LAYER: &str = "Atlas has four layers.";
pub(crate) const NO_FOLDER: &str = "The preset folder is not available.";

/// Message for a preset that belongs to another processor.
pub(crate) fn wrong_processor(preset: &str, needs: &str) -> String {
    format!("{preset} is a preset for {needs}.")
}

/// Where a loaded preset came from, so the arrows know the next one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LoadedPreset {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) config: studio_plugin::ProcessorConfig,
}
