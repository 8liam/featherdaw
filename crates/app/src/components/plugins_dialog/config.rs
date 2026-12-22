//! Plugins dialog strings and layout.

pub(super) const TITLE: &str = "Plugins";
pub(super) const WIDTH: f32 = 840.0;
pub(super) const LIST_HEIGHT: f32 = 440.0;
pub(super) const VENDOR_WIDTH: f32 = 200.0;
pub(super) const KIND_WIDTH: f32 = 90.0;
pub(super) const CATEGORY_WIDTH: f32 = 130.0;
pub(super) const RESCAN: &str = "Rescan";
pub(super) const SANDBOX: &str = "Run plugins sandboxed";
pub(super) const SANDBOX_TIP: &str = "Each plugin gets its own process, so a crash \
    only silences that plugin. A slot or channel menu can choose otherwise.";
pub(super) const SCANNING: &str = "Scanning for plugins...";
pub(super) const FOUND: &str = "plugins found";
pub(super) const INSTRUMENT: &str = "Instrument";
pub(super) const EFFECT: &str = "Effect";
pub(super) const FAILED: &str = "Could not load, skipped until the plugin changes or Rescan";
pub(super) const UNKNOWN_VENDOR: &str = "Unknown vendor";
pub(super) const FOLDERS_NOTE: &str = "Standard plugin folders are scanned. Add folders with the \
    CLAP_PATH and VST3_PATH environment variables. Plugins load in a separate process while \
    scanning, so a broken one cannot crash FeatherDAW.";
