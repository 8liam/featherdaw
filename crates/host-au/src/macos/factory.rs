//! Listing Audio Units and one factory per class.

use std::path::PathBuf;
use std::sync::Arc;

use studio_host_common::{PluginDescriptor, PluginFormat, PluginKind, param_queue};
use studio_plugin::{
    ParamChange, ParamChangeKind, ParamId, PluginError, ProcessSetup, ProcessorFactory,
    ProcessorInfo, ProcessorInstance, ProcessorState,
};

use super::codes::{format_id, parse_format_id};
use super::config::{
    FALLBACK_SETUP, LISTED_TYPES, NAME_SEPARATOR, TYPE_CATEGORIES, TYPE_EFFECT, TYPE_INSTRUMENT,
};
use super::controller::AuController;
use super::ffi::{Component, Description, Listener, ListenerEvent, RenderInput, Unit};
use super::params;
use super::processor::AuProcessor;

/// Every instrument and effect component the system knows.
pub(crate) fn list_plugins() -> Vec<PluginDescriptor> {
    let mut found = Vec::new();
    for component_type in LISTED_TYPES {
        let wanted = Description {
            component_type,
            component_sub_type: 0,
            component_manufacturer: 0,
            component_flags: 0,
            component_flags_mask: 0,
        };
        for component in Component::find_all(&wanted) {
            let Some(description) = component.description() else {
                continue;
            };
            let full = component.name().unwrap_or_default();
            let (vendor, name) = full
                .split_once(NAME_SEPARATOR)
                .map_or((String::new(), full.clone()), |(vendor, name)| {
                    (vendor.to_owned(), name.to_owned())
                });
            found.push(PluginDescriptor {
                format: PluginFormat::Au,
                format_id: format_id(&description),
                name,
                vendor,
                version: component.version(),
                kind: if component_type == TYPE_INSTRUMENT {
                    PluginKind::Instrument
                } else {
                    PluginKind::Effect
                },
                category: TYPE_CATEGORIES
                    .iter()
                    .find(|(kind, _)| *kind == component_type)
                    .map_or_else(String::new, |(_, label)| (*label).to_owned()),
                path: PathBuf::new(),
            });
        }
    }
    found
}

/// Creates instances of one Audio Unit.
pub(crate) struct AuFactory {
    descriptor: PluginDescriptor,
    info: ProcessorInfo,
}

impl AuFactory {
    pub(crate) fn shared(descriptor: PluginDescriptor) -> Arc<dyn ProcessorFactory> {
        let info = descriptor.info();
        Arc::new(Self { descriptor, info })
    }

    fn fail(&self, reason: impl Into<String>) -> PluginError {
        PluginError::CreateFailed {
            id: self.info.id.clone(),
            reason: reason.into(),
        }
    }
}

impl ProcessorFactory for AuFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        self.create_prepared(state, &FALLBACK_SETUP)
    }

    fn create_prepared(
        &self,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        let description = parse_format_id(&self.descriptor.format_id)
            .ok_or_else(|| self.fail("the Audio Unit id is not valid"))?;
        let component = Component::find(&description)
            .ok_or_else(|| self.fail("the Audio Unit is not installed"))?;
        let mut unit =
            Unit::open(component).map_err(|status| self.fail(format!("open failed ({status})")))?;
        let instrument = description.component_type == TYPE_INSTRUMENT;
        let effect = !instrument;
        unit.set_format(setup.sample_rate, effect)
            .map_err(|status| self.fail(format!("stereo float is not supported ({status})")))?;
        let max_frames = u32::try_from(setup.max_block_frames).unwrap_or(u32::MAX);
        unit.set_max_frames(max_frames)
            .map_err(|status| self.fail(format!("block size rejected ({status})")))?;
        let mut input = effect.then(|| RenderInput::new(setup.max_block_frames));
        if let Some(input) = input.as_mut() {
            unit.set_render_input(input)
                .map_err(|status| self.fail(format!("no audio input ({status})")))?;
        }
        unit.initialize()
            .map_err(|status| self.fail(format!("initialize failed ({status})")))?;
        if !state.blob.is_empty() {
            unit.set_class_info(&state.blob.0)
                .map_err(|status| PluginError::InvalidState {
                    id: self.info.id.clone(),
                    reason: format!("the Audio Unit rejected its state ({status})"),
                })?;
        }
        let params = params::descriptors(&unit);
        for value in &state.params {
            if params.iter().any(|param| param.id == value.id) {
                unit.set_parameter(value.id.0, value.value as f32, 0);
            }
        }
        let latency = (unit.latency_seconds() * f64::from(setup.sample_rate)).round() as u32;
        let unit = Arc::new(unit);

        let (mut sender, receiver) = param_queue();
        let ids: Vec<u32> = params.iter().map(|param| param.id.0).collect();
        let listener = Listener::new(
            &unit,
            &ids,
            Box::new(move |id, value, event| {
                let kind = match event {
                    ListenerEvent::Begin => ParamChangeKind::Begin,
                    ListenerEvent::Value => ParamChangeKind::Value,
                    ListenerEvent::End => ParamChangeKind::End,
                };
                sender.push(ParamChange {
                    id: ParamId(id),
                    value: f64::from(value),
                    kind,
                });
            }),
        );
        let notes = description.component_type != TYPE_EFFECT;
        let processor = AuProcessor::new(Arc::clone(&unit), input, notes, latency, *setup);
        let controller = AuController::new(unit, params, listener, receiver);
        Ok(ProcessorInstance {
            processor: Box::new(processor),
            controller: Box::new(controller),
        })
    }
}
