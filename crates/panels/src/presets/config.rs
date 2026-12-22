//! Preset labels and messages.

use std::path::PathBuf;

pub(crate) const LOAD_PRESET: &str = "Load preset";
pub(crate) const ADD_PRESET: &str = "Add preset instrument";
pub(crate) const LOAD_SAMPLE: &str = "Load sample";
pub(crate) const LOAD_WAVETABLE: &str = "Load wavetable";
pub(crate) const NO_WAVETABLES: &str = "Only Prism and Wavetable load wavetables.";
pub(crate) const REMOVED: &str = "That instrument or effect was removed.";
pub(crate) const EFFECT_NEEDS_SLOT: &str =
    "Open the effect's editor and load the preset there. It is not an instrument.";
pub(crate) const NOT_A_SAMPLER: &str =
    "Only the Sampler, Grain Cloud, Filament, Prism and Wavetable load audio files.";
pub(crate) const NOT_AUDIO: &str = "That file is not a supported audio file.";
pub(crate) const LOAD_PATCH: &str = "Load Atlas patch";
pub(crate) const NOT_AN_ATLAS: &str = "Only the Atlas instrument plays SFZ and SF2 patches.";
pub(crate) const NOT_AN_ATLAS_LAYER: &str = "Atlas has four layers.";
pub(crate) const NO_FOLDER: &str = "The preset folder is not available.";
pub(crate) const NOT_BUILTIN: &str = "Randomize works on built-in instruments and effects.";
/// Undo label of a randomize.
pub(crate) const RANDOMIZE: &str = "Randomize";
/// Undo label of switching A/B compare slots.
pub(crate) const COMPARE: &str = "Compare A/B";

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

/// Undo label of loading a Loop Slicer loop.
pub(crate) const LOAD_LOOP: &str = "Load loop";
/// Undo label of cutting the loaded loop again.
pub(crate) const SLICE_LOOP: &str = "Slice loop";
/// Undo label of adding, moving or removing a slice marker.
pub(crate) const EDIT_MARKERS: &str = "Edit slice markers";
/// Undo label of sending a slice to the playlist.
pub(crate) const PLACE_SLICE: &str = "Send slice to playlist";
pub(crate) const MISSING_LOOP: &str = "The loop file is missing.";
pub(crate) const NO_TRACK: &str = "The playlist has no track for the slice.";
/// Undo label of loading a Drum Pads sample.
pub(crate) const LOAD_PAD: &str = "Load pad sample";
/// Undo label of dumping slices to the piano roll.
pub(crate) const DUMP_SLICES: &str = "Dump slices to piano roll";
/// Hint for a sample dropped on a Drum Pads channel row.
pub(crate) const DROP_ON_PAD: &str = "Drop the sample on a pad in the Drum Pads editor";
