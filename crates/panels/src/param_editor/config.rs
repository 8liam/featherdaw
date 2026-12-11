//! Parameter editor labels and layout constants.

pub(super) const WIDTH: f32 = 460.0;
pub(super) const CELL_WIDTH: f32 = 96.0;
pub(super) const GAP: f32 = 8.0;
/// Line height of a parameter name.
pub(super) const NAME_LINE: f32 = 16.0;
/// Lines a parameter name may take. Every name reserves them all, so the
/// values in a row line up.
pub(super) const NAME_LINES: usize = 2;
pub(super) const PARAM_ID: &str = "param";
pub(super) const REMOVED: &str = "This instrument or effect was removed.";
pub(super) const LOADING: &str = "Loading parameters...";
pub(super) const NO_PARAMS: &str = "This plugin has no parameters.";
pub(super) const NOT_INSTALLED: &str =
    "This plugin is not installed. Its settings stay in the project and load again once it is.";
pub(super) const PLUGIN_WINDOW: &str = "Plugin window";
pub(super) const PLUGIN_WINDOW_TOOLTIP: &str = "Open or close the plugin's own editor";
pub(super) const PRESET_MENU: &str = "preset-menu";
pub(super) const PRESET_MENU_WIDTH: f32 = 168.0;
pub(super) const PRESET_MENU_HEIGHT: f32 = 320.0;
pub(super) const PRESETS_LABEL: &str = "Presets";
pub(super) const MODIFIED_MARK: &str = " *";
pub(super) const PREVIOUS: &str = "‹";
pub(super) const NEXT: &str = "›";
pub(super) const PREVIOUS_TOOLTIP: &str = "Previous preset";
pub(super) const NEXT_TOOLTIP: &str = "Next preset";
pub(super) const MENU_TOOLTIP: &str = "Choose a preset";
pub(super) const SAVE: &str = "Save preset";
pub(super) const SAVE_TOOLTIP: &str = "Save this setup as a preset file";
pub(super) const LOAD: &str = "Load preset";
pub(super) const LOAD_TOOLTIP: &str = "Load a preset file for this plugin";
pub(super) const NO_PRESETS: &str = "No presets for this plugin yet";
pub(super) const LOAD_SAMPLE: &str = "Load sample";
pub(super) const LOAD_SAMPLE_TOOLTIP: &str = "Pick an audio file for the Sampler";
pub(super) const LOAD_WAVETABLE: &str = "Load wavetable";
pub(super) const LOAD_WAVETABLE_TOOLTIP: &str =
    "Pick a wavetable file for Prism's Imported table (2048 samples per frame)";
pub(super) const SAMPLE_NAME_ID: &str = "sampler-file";
pub(super) const ATLAS_LAYER_ID: &str = "atlas-layer";
pub(super) const ATLAS_MENU_WIDTH: f32 = 220.0;
pub(super) const ATLAS_LAYER_TOOLTIP: &str = "Choose this layer's patch";
pub(super) const ATLAS_EMPTY: &str = "Empty";
pub(super) const ATLAS_LOAD_FILE: &str = "Load SFZ or SF2 file...";
pub(super) const ATLAS_CLEAR: &str = "Empty layer";
pub(super) const ATLAS_NEXT_PRESET: &str = "Next SF2 preset";
pub(super) const ATLAS_PREVIOUS_PRESET: &str = "Previous SF2 preset";
pub(super) const ATLAS_PICK_PROMPT: &str = "Load Atlas patch";
pub(super) const ATLAS_NOT_PATCH: &str = "Atlas loads .sfz and .sf2 files.";

/// Label of layer `index` (from 0) with its patch.
pub(super) fn atlas_layer_label(index: usize, patch: &str) -> String {
    format!("Layer {}: {patch}", index + 1)
}
pub(super) const NEW_PRESET_FILE: &str = "My preset.ospreset";
