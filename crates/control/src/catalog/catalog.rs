//! Processor catalog reads and command checks against the registry.

use studio_core::{AutomationTarget, EditError, ProcessorKey, Project};
use studio_plugin::builtin::resynthesis_file;
use studio_plugin::{
    ParamId, ParamKind, ParamUnit, ProcessSetup, ProcessorConfig, ProcessorId, ProcessorInstance,
    Registry, StateBlob,
};

use super::chain;
use super::types::CatalogQuery;
use crate::apply::{current_points, impulse_config, owner_config};
use crate::command::Command;
use crate::config::{
    CATALOG_BLOCK_FRAMES, CATALOG_SAMPLE_RATE, KIND_EFFECT, KIND_INSTRUMENT, TOGGLE_CHOICES,
};
use crate::error::{ControlError, Invalid};
use crate::hints::explain;
use crate::model::{ParamUnitSpec, ProcessorKindSpec};
use crate::view::{ParamView, ProcessorView, Response};

const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: CATALOG_SAMPLE_RATE,
    max_block_frames: CATALOG_BLOCK_FRAMES,
};

/// Answers one catalog query. Parameter lists come from a temporary instance.
pub fn query_catalog(
    registry: &Registry,
    project: &Project,
    query: CatalogQuery,
) -> Result<Response, ControlError> {
    read(registry, project, query).map_err(|error| explain(project, error))
}

fn read(
    registry: &Registry,
    project: &Project,
    query: CatalogQuery,
) -> Result<Response, ControlError> {
    match query {
        CatalogQuery::Processors { kind } => Ok(Response::Processors {
            processors: registry
                .list()
                .filter(|info| kind.is_none_or(|kind| info.kind == kind.into()))
                .map(|info| ProcessorView {
                    id: info.id.0.clone(),
                    name: info.name.clone(),
                    vendor: info.vendor.clone(),
                    kind: info.kind.into(),
                })
                .collect(),
        }),
        CatalogQuery::ProcessorParams { processor } => {
            let config = ProcessorConfig::new(ProcessorId::new(processor));
            params(registry, &config)
        }
        CatalogQuery::Chain { owner } => {
            Ok(Response::Chain(chain::view(registry, project, owner)?))
        }
        CatalogQuery::OwnerParams { owner } => {
            let key = ProcessorKey::from(owner);
            let config = owner_config(project, key).ok_or(EditError::NoProcessor(key))?;
            params(registry, &config)
        }
    }
}

pub(super) fn instantiate(
    registry: &Registry,
    config: &ProcessorConfig,
) -> Result<ProcessorInstance, ControlError> {
    // The parameters do not depend on the file, which takes long to analyze.
    let bare = resynthesis_file(config).map(|_| {
        let mut bare = config.clone();
        bare.state.blob = StateBlob::default();
        bare
    });
    registry
        .instantiate(bare.as_ref().unwrap_or(config), &SETUP)
        .map_err(|_| ControlError::UnknownProcessor(config.processor.0.clone()))
}

fn params(registry: &Registry, config: &ProcessorConfig) -> Result<Response, ControlError> {
    let instance = instantiate(registry, config)?;
    let controller = instance.controller;
    let saved = |id: ParamId| {
        config
            .state
            .params
            .iter()
            .find(|param| param.id == id)
            .map(|param| param.value)
    };
    let params = controller
        .params()
        .iter()
        .map(|param| {
            let value = saved(param.id).unwrap_or(param.default);
            ParamView {
                id: param.id.0,
                name: param.name.to_string(),
                min: param.min,
                max: param.max,
                default: param.default,
                value,
                display: controller.format_value(param.id, value),
                unit: unit(param.unit()),
                choices: choices(&param.kind),
            }
        })
        .collect();
    Ok(Response::Params { params })
}

/// The wire form of a display unit; `None` for a bare number.
fn unit(unit: ParamUnit) -> Option<ParamUnitSpec> {
    match unit {
        ParamUnit::None => None,
        ParamUnit::Decibels => Some(ParamUnitSpec::Db),
        ParamUnit::Hertz => Some(ParamUnitSpec::Hz),
        ParamUnit::Milliseconds => Some(ParamUnitSpec::Ms),
        ParamUnit::Percent => Some(ParamUnitSpec::Percent),
        ParamUnit::Semitones => Some(ParamUnitSpec::Semitones),
    }
}

/// The labels a choice or toggle parameter takes, in value order.
fn choices(kind: &ParamKind) -> Vec<String> {
    match kind {
        ParamKind::Choice { labels } => labels.iter().map(|label| label.to_string()).collect(),
        ParamKind::Toggle => TOGGLE_CHOICES.map(str::to_owned).to_vec(),
        ParamKind::Continuous { .. } | ParamKind::Stepped { .. } => Vec::new(),
    }
}

/// Starts a create_automation without points on a processor parameter at
/// that parameter's value, which needs the registry to read. Other targets
/// need nothing; a parameter the registry cannot find is left for `apply`
/// to refuse.
pub fn fill_current_points(registry: &Registry, project: &Project, command: &mut Command) {
    let Command::CreateAutomation { target, points, .. } = command else {
        return;
    };
    let target = AutomationTarget::from(*target);
    let AutomationTarget::Processor { owner, param } = target else {
        return;
    };
    if !points.is_empty() {
        return;
    }
    let Some(config) = owner_config(project, owner) else {
        return;
    };
    let Ok(instance) = instantiate(registry, &config) else {
        return;
    };
    let descriptor = instance
        .controller
        .params()
        .iter()
        .find(|descriptor| descriptor.id == param)
        .cloned();
    if let Some(current) = current_points(project, target, descriptor.as_ref()) {
        *points = current;
    }
}

/// Checks the processor ids and parameter values a command names against
/// the registry. `apply` does not see the registry, so hosts call this first.
pub fn check_processors(
    registry: &Registry,
    project: &Project,
    command: &Command,
) -> Result<(), ControlError> {
    check(registry, project, command).map_err(|error| explain(project, error))
}

fn check(registry: &Registry, project: &Project, command: &Command) -> Result<(), ControlError> {
    match command {
        Command::AddInstrumentChannel { processor, .. }
        | Command::ImportMidi {
            processor: Some(processor),
            channel: None,
            ..
        } => check_kind(registry, processor, ProcessorKindSpec::Instrument),
        Command::AddEffect { processor, .. } | Command::ReplaceEffect { processor, .. } => {
            check_kind(registry, processor, ProcessorKindSpec::Effect)
        }
        Command::SetProcessorParam {
            owner,
            param,
            value: Some(value),
        } => {
            let key = ProcessorKey::from(*owner);
            let config = owner_config(project, key).ok_or(EditError::NoProcessor(key))?;
            check_param(registry, &config, *param, *value)
        }
        Command::EditChain { owner, ops } => chain::check(registry, project, *owner, ops),
        // The impulse file decodes here, so a bad file fails before the edit.
        Command::SetEffectImpulse {
            slot,
            file,
            stretch,
        } => {
            let config = impulse_config(project, *slot, file.as_deref(), *stretch)?;
            registry
                .instantiate(&config, &SETUP)
                .map(|_| ())
                .map_err(|error| Invalid::Impulse(error.to_string()).into())
        }
        _ => Ok(()),
    }
}

fn check_kind(
    registry: &Registry,
    processor: &str,
    wanted: ProcessorKindSpec,
) -> Result<(), ControlError> {
    let factory = registry
        .get(&ProcessorId::new(processor))
        .ok_or_else(|| ControlError::UnknownProcessor(processor.to_owned()))?;
    if ProcessorKindSpec::from(factory.info().kind) == wanted {
        return Ok(());
    }
    Err(ControlError::WrongProcessorKind {
        processor: processor.to_owned(),
        wanted: match wanted {
            ProcessorKindSpec::Instrument => KIND_INSTRUMENT,
            ProcessorKindSpec::Effect => KIND_EFFECT,
        },
    })
}

pub(super) fn check_param(
    registry: &Registry,
    config: &ProcessorConfig,
    param: u32,
    value: f64,
) -> Result<(), ControlError> {
    let instance = instantiate(registry, config)?;
    let descriptors = instance.controller.params();
    let (min, max) = descriptors
        .iter()
        .find(|descriptor| descriptor.id == ParamId(param))
        .map(|descriptor| (descriptor.min, descriptor.max))
        .ok_or_else(|| ControlError::UnknownParam {
            processor: config.processor.0.clone(),
            param,
            valid: descriptors
                .iter()
                .map(|descriptor| descriptor.id.0.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        })?;
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(Invalid::ParamValue {
            param,
            value,
            min,
            max,
        }
        .into());
    }
    Ok(())
}
