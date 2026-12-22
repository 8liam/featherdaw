//! Pointing the Sampler, Grain Cloud or Filament at a file, or the oscillators of Prism and
//! Wavetable at wavetable files.

use std::borrow::Cow;
use std::path::Path;

use gpui::{App, Context};
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_library::config::AUDIO_EXTENSIONS;
use studio_plugin::builtin::{
    FILAMENT_ID, GRAIN_ID, SAMPLER_ID, imports_wavetables, is_picture, sample_blob,
    set_resynthesis, set_wavetable,
};
use studio_plugin::{PluginError, ProcessorConfig};
use studio_state::{AppState, ProjectStore};

use super::config::*;

/// Sets the sample of the Sampler (or the imported wavetables of Prism and Wavetable) at
/// `key` to `path`, keeping its parameters,
/// as one undo step. A file inside the packs folder is saved as a `pack:/`
/// reference. The file is decoded when the engine rebuilds the processor,
/// on the UI thread, never on the audio thread. Filament also takes a
/// picture, and starts playing the file once it has been analyzed.
pub fn load_sample(key: ProcessorKey, path: &Path, cx: &mut App) -> Result<(), String> {
    let project = AppState::global(cx).project.clone();
    let resynthesizes = project
        .read(cx)
        .project()
        .processor(key)
        .is_some_and(|config| config.processor.as_str() == FILAMENT_ID);
    if resynthesizes {
        return load_resynthesis(key, path, cx);
    }
    check_audio(path)?;
    project.update(cx, |store, cx| {
        let mut config = store.project().processor(key).cloned().ok_or(REMOVED)?;
        match config.processor.as_str() {
            SAMPLER_ID | GRAIN_ID => config.state.blob = sample_blob(path),
            processor if imports_wavetables(processor) => {
                set_wavetable(processor, &mut config.state, None, Some(reference(path)))
                    .map_err(|error| error.to_string())?;
            }
            _ => return Err(NOT_A_SAMPLER.to_owned()),
        }
        apply(store, key, config, LOAD_SAMPLE, cx)
    })
}

/// Analyzes `path` in the background, then gives it to the Filament at
/// `key`. Until then the old sound stays, and it stays for good if the file
/// is no use; the engine bridge shows how it goes.
fn load_resynthesis(key: ProcessorKey, path: &Path, cx: &mut App) -> Result<(), String> {
    if !is_picture(path) {
        check_audio(path)?;
    }
    let app = AppState::global(cx);
    let project = app.project.clone();
    let engine = app.engine.clone();
    let path = path.to_path_buf();
    let file = path.clone();
    let done = move |result: Result<(), PluginError>, cx: &mut App| {
        if result.is_err() {
            return;
        }
        let applied = project.update(cx, |store, cx| {
            let mut config = store
                .project()
                .processor(key)
                .filter(|config| config.processor.as_str() == FILAMENT_ID)
                .cloned()
                .ok_or(REMOVED)?;
            set_resynthesis(&mut config.state, &file);
            apply(store, key, config, LOAD_SAMPLE, cx)
        });
        if let Err(error) = applied {
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |state, cx| state.set_hint(error, cx));
        }
    };
    engine.update(cx, |bridge, cx| bridge.analyze_for(key, path, done, cx));
    Ok(())
}

/// Points one oscillator (0 is the first) of Prism or Wavetable at a
/// wavetable file, or clears it with `None`, as one undo step. Loading also
/// makes the oscillator play it.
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
        let processor = config.processor.as_str();
        if !imports_wavetables(processor) {
            return Err(NO_WAVETABLES.to_owned());
        }
        set_wavetable(
            processor,
            &mut config.state,
            Some(oscillator),
            path.map(reference),
        )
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
