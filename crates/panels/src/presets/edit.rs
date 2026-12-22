//! Editor-side preset actions: randomize, A/B recall and saving a named,
//! tagged user preset. Each change is a single undo step.

use std::borrow::Cow;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::App;
use studio_core::{Edit, EditLabel, ProcessorKey};
use studio_plugin::{Preset, ProcessorConfig, RandomAmount, builtin_params, randomize_state};
use studio_state::AppState;

use super::config::*;

/// The current setup of `key`, with a hosted plugin's own state read fresh,
/// since the project's copy can lag behind.
pub(crate) fn live_config(key: ProcessorKey, cx: &mut App) -> Result<ProcessorConfig, String> {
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
    Ok(config)
}

/// Replaces the processor of `key` with `config`, as one undo step named
/// `label`. Nothing happens when it already plays `config`.
pub(crate) fn set_config(
    key: ProcessorKey,
    config: ProcessorConfig,
    label: &'static str,
    cx: &mut App,
) -> Result<(), String> {
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let current = store.project().processor(key).ok_or(REMOVED)?;
        if *current == config {
            return Ok(());
        }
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
    })
}

/// Randomizes the parameters of the built-in at `key` by `amount`.
pub(crate) fn randomize(
    key: ProcessorKey,
    amount: RandomAmount,
    cx: &mut App,
) -> Result<(), String> {
    let current = AppState::global(cx)
        .project
        .read(cx)
        .project()
        .processor(key)
        .cloned()
        .ok_or(REMOVED)?;
    let params = builtin_params(&current).ok_or(NOT_BUILTIN)?;
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    let state = randomize_state(&current.state, &params, amount, seed);
    let config = ProcessorConfig {
        processor: current.processor,
        state,
        sandbox: None,
    };
    set_config(key, config, RANDOMIZE, cx)
}

/// Saves the setup of `key` as the user preset `name` with `tags`.
pub(crate) fn save_user(
    key: ProcessorKey,
    name: &str,
    tags: &[String],
    cx: &mut App,
) -> Result<(PathBuf, Preset), String> {
    let config = live_config(key, cx)?;
    studio_project::save_user_preset(config, name, tags).map_err(|error| error.to_string())
}
