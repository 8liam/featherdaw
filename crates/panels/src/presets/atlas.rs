//! Pointing an Atlas layer at a patch.

use std::borrow::Cow;

use gpui::App;
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::builtin::{ATLAS_ID, ATLAS_LAYERS, AtlasPatch, AtlasState, check_atlas_patch};
use studio_state::AppState;

use super::config::*;

/// Sets layer `layer` of the Atlas at `key` to `patch` (`None` empties it),
/// keeping its parameters, as one undo step. The patch is checked first; the
/// engine decodes it when it rebuilds the processor, never on the audio thread.
pub fn load_atlas_layer(
    key: ProcessorKey,
    layer: usize,
    patch: Option<AtlasPatch>,
    cx: &mut App,
) -> Result<(), String> {
    if layer >= ATLAS_LAYERS {
        return Err(NOT_AN_ATLAS_LAYER.to_owned());
    }
    if let Some(patch) = &patch {
        check_atlas_patch(patch).map_err(|error| error.to_string())?;
    }
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let mut config = store.project().processor(key).cloned().ok_or(REMOVED)?;
        if config.processor.as_str() != ATLAS_ID {
            return Err(NOT_AN_ATLAS.to_owned());
        }
        let mut state = AtlasState::from_blob(&config.state.blob).map_err(|e| e.to_string())?;
        state.layers[layer] = patch;
        config.state.blob = state.to_blob();
        store
            .apply(
                Edit::Batch {
                    label: EditLabel(Cow::Borrowed(LOAD_PATCH)),
                    edits: vec![Edit::SetProcessor {
                        target: key,
                        config,
                    }],
                },
                cx,
            )
            .map_err(|error| error.to_string())
    })
}
