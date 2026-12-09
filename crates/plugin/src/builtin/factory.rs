//! A factory for processors whose whole state is their parameters.

use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::Processor;
use crate::registry::{ParamController, ProcessorFactory, ProcessorInfo, ProcessorInstance};
use crate::state::ProcessorState;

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
        for param in &params {
            let value = state.param(param.id).unwrap_or(param.default);
            processor.set_param(param.id, param.clamp(value));
        }
        Ok(ProcessorInstance {
            processor,
            controller: Box::new(ParamController::new(params)),
        })
    }
}
