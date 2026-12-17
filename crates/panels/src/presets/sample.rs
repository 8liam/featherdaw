//! Pointing the Sampler at a sample file, or Prism's oscillators at
//! wavetable files.

use std::borrow::Cow;
use std::path::Path;

use gpui::{App, Context};
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_library::config::AUDIO_EXTENSIONS;
use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{GRAIN_ID, PRISM_ID, SAMPLER_ID, sample_blob, set_prism_wavetable};
use studio_state::{AppState, ProjectStore};

use super::config::*;

/// Sets the sample of the Sampler (or the imported wavetable of Prism) at
/// `key` to `path`, keeping its parameters,
/// as one undo step. A file inside the packs folder is saved as a `pack:/`
/// reference. The file is decoded when the engine rebuilds the processor,
/// on the UI thread, never on the audio thread.
pub fn load_sample(key: ProcessorKey, path: &Path, cx: &mut App) -> Result<(), String> {
    check_audio(path)?;
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let mut config = store.project().processor(key).cloned().ok_or(REMOVED)?;
        match config.processor.as_str() {
            SAMPLER_ID | GRAIN_ID => config.state.blob = sample_blob(path),
            PRISM_ID => set_prism_wavetable(&mut config.state, None, Some(reference(path)))
                .map_err(|error| error.to_string())?,
            _ => return Err(NOT_A_SAMPLER.to_owned()),
        }
        apply(store, key, config, LOAD_SAMPLE, cx)
    })
}

/// Points one Prism oscillator (0 is A) at a wavetable file, or clears it
/// with `None`, as one undo step. Loading also selects its Imported table.
pub fn load_wavetable(
    key: ProcessorKey,
    oscillator: usize,
    path: Option<&Path>,
    cx: &mut App,
) -> Result<(), String> {
    if let Some(path) = path {
        check_audio(path)?;
    }
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let mut config = store.project().processor(key).cloned().ok_or(REMOVED)?;
        if config.processor.as_str() != PRISM_ID {
            return Err(NOT_PRISM.to_owned());
        }
        set_prism_wavetable(&mut config.state, Some(oscillator), path.map(reference))
            .map_err(|error| error.to_string())?;
        apply(store, key, config, LOAD_WAVETABLE, cx)
    })
}

/// A path as a blob stores it: a `pack:/` reference inside the packs folder.
fn reference(path: &Path) -> String {
    String::from_utf8_lossy(&sample_blob(path).0).into_owned()
}

fn check_audio(path: &Path) -> Result<(), String> {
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
    if known {
        Ok(())
    } else {
        Err(NOT_AUDIO.to_owned())
    }
}

fn apply(
    store: &mut ProjectStore,
    key: ProcessorKey,
    config: ProcessorConfig,
    label: &'static str,
    cx: &mut Context<ProjectStore>,
) -> Result<(), String> {
    store
        .apply(
            Edit::Batch {
                label: EditLabel(Cow::Borrowed(label)),
                edits: vec![Edit::SetProcessor {
                    target: key,
                    config,
                }],
            },
            cx,
        )
        .map_err(|error| error.to_string())
}
