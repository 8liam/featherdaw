//! Saving the current setup as a preset file.

use std::path::Path;

use gpui::App;
use studio_core::ProcessorKey;
use studio_plugin::Preset;
use studio_project::save_preset;
use studio_state::AppState;

use super::config::*;

/// Writes the setup of `key` to `path`, named after the file. A hosted plugin
/// is asked for its state first, since the project's copy can lag behind.
pub(crate) fn save_from(key: ProcessorKey, path: &Path, cx: &mut App) -> Result<Preset, String> {
    let app = AppState::global(cx);
    let mut config = app
        .project
        .read(cx)
        .project()
        .processor(key)
        .cloned()
        .ok_or(REMOVED)?;
    let engine = app.engine.clone();
    if let Some(blob) = engine.update(cx, |engine, _| {
        engine
            .processors_mut()
            .controller_mut(key)
            .and_then(|controller| controller.save_blob())
    }) {
        config.state.blob = blob;
    }
    let name = path.file_stem().map_or_else(
        || "Preset".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let preset = Preset::new(name, config);
    save_preset(path, &preset).map_err(|error| error.to_string())?;
    Ok(preset)
}
