//! Pointing the Sampler at a sample file, or Prism at a wavetable file.

use std::borrow::Cow;
use std::path::Path;

use gpui::App;
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_library::config::AUDIO_EXTENSIONS;
use studio_plugin::builtin::{GRAIN_ID, PRISM_ID, SAMPLER_ID, sample_blob};
use studio_state::AppState;

use super::config::*;

/// Sets the sample of the Sampler (or the imported wavetable of Prism) at
/// `key` to `path`, keeping its parameters,
/// as one undo step. A file inside the packs folder is saved as a `pack:/`
/// reference. The file is decoded when the engine rebuilds the processor,
/// on the UI thread, never on the audio thread.
pub fn load_sample(key: ProcessorKey, path: &Path, cx: &mut App) -> Result<(), String> {
    let known = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            AUDIO_EXTENSIONS.iter().any(|(names, _)| {
                names
                    .iter()
                    .any(|name| extension.eq_ignore_ascii_case(name))
            })
        });
    if !known {
        return Err(NOT_AUDIO.to_owned());
    }
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let mut config = store.project().processor(key).cloned().ok_or(REMOVED)?;
        if !matches!(config.processor.as_str(), SAMPLER_ID | PRISM_ID | GRAIN_ID) {
            return Err(NOT_A_SAMPLER.to_owned());
        }
        config.state.blob = sample_blob(path);
        store
            .apply(
                Edit::Batch {
                    label: EditLabel(Cow::Borrowed(LOAD_SAMPLE)),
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
