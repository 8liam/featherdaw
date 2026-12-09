//! Putting a preset into the project.

use std::borrow::Cow;
use std::path::Path;

use gpui::App;
use studio_core::{Channel, ChannelId, Edit, EditLabel, ProcessorKey};
use studio_plugin::{Preset, ProcessorKind};
use studio_project::load_preset;
use studio_state::AppState;

use super::config::*;

/// Replaces the processor of `key` with the preset, as one undo step. The
/// preset must be for the same processor kind.
pub(crate) fn apply_to(key: ProcessorKey, preset: &Preset, cx: &mut App) -> Result<(), String> {
    let project = AppState::global(cx).project.clone();
    project.update(cx, |store, cx| {
        let current = store.project().processor(key).ok_or(REMOVED)?;
        if current.processor != preset.config.processor {
            return Err(wrong_processor(
                &preset.name,
                preset.config.processor.as_str(),
            ));
        }
        store
            .apply(
                Edit::Batch {
                    label: EditLabel(Cow::Borrowed(LOAD_PRESET)),
                    edits: vec![Edit::SetProcessor {
                        target: key,
                        config: preset.config.clone(),
                    }],
                },
                cx,
            )
            .map_err(|error| error.to_string())
    })
}

/// Adds an instrument channel named after the preset and selects it.
fn add_instrument(preset: &Preset, cx: &mut App) -> Result<ChannelId, String> {
    let app = AppState::global(cx);
    let kind = app
        .engine
        .read(cx)
        .processors()
        .registry()
        .get(&preset.config.processor)
        .map(|factory| factory.info().kind)
        .ok_or_else(|| format!("{} is not installed.", preset.config.processor))?;
    if kind != ProcessorKind::Instrument {
        return Err(EFFECT_NEEDS_SLOT.to_owned());
    }
    let project = app.project.clone();
    let workspace = app.workspace.clone();
    let id = project.update(cx, |store, cx| {
        let index = store.project().channels.len();
        let id = store.allocate_channel_id();
        let channel = Channel::instrument(id, preset.name.clone(), preset.config.clone());
        store
            .apply(
                Edit::Batch {
                    label: EditLabel(Cow::Borrowed(ADD_PRESET)),
                    edits: vec![Edit::AddChannel { channel, index }],
                },
                cx,
            )
            .map(|()| id)
            .map_err(|error| error.to_string())
    })?;
    workspace.update(cx, |state, cx| {
        state.set_selected_channels([id].into_iter().collect(), cx);
    });
    Ok(id)
}

/// Loads a preset file from the browser: into the selected channel when it
/// plays the same processor, otherwise onto a new instrument channel.
pub(crate) fn open_in_project(path: &Path, cx: &mut App) -> Result<(), String> {
    let preset = load_preset(path).map_err(|error| error.to_string())?;
    let app = AppState::global(cx);
    let selected = app.workspace.read(cx).selected_channels.first().copied();
    let same = selected.filter(|id| {
        app.project
            .read(cx)
            .project()
            .channel(*id)
            .and_then(Channel::processor)
            .is_some_and(|config| config.processor == preset.config.processor)
    });
    match same {
        Some(id) => apply_to(ProcessorKey::Channel(id), &preset, cx),
        None => add_instrument(&preset, cx).map(|_| ()),
    }
}
