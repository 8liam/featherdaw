//! Loading a factory or user preset into an instrument channel or effect slot.

use std::path::Path;

use std::time::{SystemTime, UNIX_EPOCH};
use studio_core::{Edit, EditError, ProcessorKey, Project};
use studio_library::presets::is_preset;

use studio_plugin::{
    Preset, ProcessorConfig, ProcessorId, build_factory_preset, builtin_params, factory_entries,
    find_factory_preset, randomize_state,
};

use super::types::Built;
use crate::command::{PresetSpec, RandomAmountSpec};
use crate::config::NO_COMPATIBLE_PRESETS;
use crate::error::{ControlError, Invalid};
use crate::model::ProcessorOwner;

/// Replaces the owner's processor config with the preset's, as one edit.
/// The preset must be for the processor the owner already plays.
pub(super) fn load(
    project: &Project,
    owner: ProcessorOwner,
    spec: &PresetSpec,
) -> Result<Built, ControlError> {
    let key = ProcessorKey::from(owner);
    let current = project.processor(key).ok_or(EditError::NoProcessor(key))?;
    let preset = resolve(spec)?;
    check_processor(&preset, &current.processor)?;
    Ok(Built::done(vec![Edit::SetProcessor {
        target: key,
        config: preset.config,
    }]))
}

/// Randomizes the owner's built-in processor parameters, as one edit.
pub(super) fn randomize(
    project: &Project,
    owner: ProcessorOwner,
    amount: RandomAmountSpec,
    seed: Option<u64>,
) -> Result<Built, ControlError> {
    let key = ProcessorKey::from(owner);
    let current = project.processor(key).ok_or(EditError::NoProcessor(key))?;
    let params =
        builtin_params(current).ok_or_else(|| Invalid::NotBuiltin(current.processor.0.clone()))?;
    let seed = seed.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as u64)
    });
    let state = randomize_state(&current.state, &params, amount.into(), seed);
    Ok(Built::done(vec![Edit::SetProcessor {
        target: key,
        config: ProcessorConfig {
            processor: current.processor.clone(),
            state,
            sandbox: None,
        },
    }]))
}

/// The config of a preset, which must be for `processor`.
pub(super) fn config_for(
    spec: &PresetSpec,
    processor: &ProcessorId,
) -> Result<ProcessorConfig, ControlError> {
    let preset = resolve(spec)?;
    check_processor(&preset, processor)?;
    Ok(preset.config)
}

/// The config of factory preset `id`, for `processor` when one is given.
pub(super) fn factory_config(
    id: &str,
    processor: Option<&ProcessorId>,
) -> Result<ProcessorConfig, ControlError> {
    let preset = resolve(&PresetSpec::Factory { id: id.to_owned() })?;
    if let Some(processor) = processor {
        check_processor(&preset, processor)?;
    }
    Ok(preset.config)
}

fn check_processor(preset: &Preset, target: &ProcessorId) -> Result<(), Invalid> {
    if preset.config.processor == *target {
        return Ok(());
    }
    Err(Invalid::PresetProcessor {
        preset: preset.config.processor.0.clone(),
        target: target.0.clone(),
        compatible: compatible(target.as_str()),
    })
}

fn resolve(spec: &PresetSpec) -> Result<Preset, ControlError> {
    match spec {
        PresetSpec::Factory { id } => {
            let entry =
                find_factory_preset(id).ok_or_else(|| Invalid::UnknownPreset(id.clone()))?;
            build_factory_preset(entry).map_err(|error| {
                Invalid::BrokenPreset {
                    id: id.clone(),
                    reason: error.to_string(),
                }
                .into()
            })
        }
        PresetSpec::File { path } => {
            check_preset_path(path)?;
            Ok(studio_project::load_preset(path)?)
        }
    }
}

fn check_preset_path(path: &Path) -> Result<(), Invalid> {
    if path.is_absolute() && is_preset(path) && path.is_file() {
        Ok(())
    } else {
        Err(Invalid::PresetPath(path.to_path_buf()))
    }
}

/// Factory preset ids for `processor`, comma separated.
fn compatible(processor: &str) -> String {
    let ids: Vec<String> = factory_entries()
        .filter(|entry| entry.processor == processor)
        .map(|entry| entry.id())
        .collect();
    if ids.is_empty() {
        NO_COMPATIBLE_PRESETS.to_owned()
    } else {
        ids.join(", ")
    }
}
