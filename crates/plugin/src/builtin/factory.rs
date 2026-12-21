//! Factories for processors whose whole state is their parameters.

use std::sync::Arc;

use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::Processor;
use crate::registry::{
    Controller, ParamController, ProcessorFactory, ProcessorInfo, ProcessorInstance,
};
use crate::state::ProcessorState;
use crate::visual::{MeterReading, MeterTap};

/// Builds a built-in processor and applies its saved parameter values.
pub(super) struct BuiltinFactory {
    pub(super) info: ProcessorInfo,
    pub(super) params: fn() -> Vec<ParamDescriptor>,
    pub(super) build: fn() -> Box<dyn Processor>,
}

impl ProcessorFactory for BuiltinFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = (self.params)();
        let mut processor = (self.build)();
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(ParamController::new(params)),
        })
    }
}

/// Like [`BuiltinFactory`], with live meters the controller serves.
pub(super) struct MeteredFactory {
    pub(super) info: ProcessorInfo,
    pub(super) params: fn() -> Vec<ParamDescriptor>,
    pub(super) build: fn(Arc<MeterTap>) -> Box<dyn Processor>,
}

impl ProcessorFactory for MeteredFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let params = (self.params)();
        let meter = MeterTap::shared();
        let mut processor = (self.build)(Arc::clone(&meter));
        apply_params(processor.as_mut(), &params, state);
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(MeteredController { params, meter }),
        })
    }
}

/// Serves the parameters and the live meters.
pub(super) struct MeteredController {
    pub(super) params: Vec<ParamDescriptor>,
    pub(super) meter: Arc<MeterTap>,
}

impl Controller for MeteredController {
    fn params(&self) -> &[ParamDescriptor] {
        &self.params
    }

    fn meters(&self) -> Option<MeterReading> {
        Some(self.meter.reading())
    }
}

pub(super) fn apply_params(
    processor: &mut dyn Processor,
    params: &[ParamDescriptor],
    state: &ProcessorState,
) {
    for param in params {
        let value = state.param(param.id).unwrap_or(param.default);
        processor.set_param(param.id, param.clamp(value));
    }
}
