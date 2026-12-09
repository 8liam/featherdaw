//! One factory per scanned VST3 class.

use std::sync::Arc;

use studio_host_common::PluginDescriptor;
use studio_plugin::{
    PluginError, ProcessSetup, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use crate::config::FALLBACK_SETUP;
use crate::ffi;

/// Creates instances of one VST3 class. The bundle is only loaded when an
/// instance is created.
pub struct Vst3Factory {
    descriptor: PluginDescriptor,
    info: ProcessorInfo,
}

impl Vst3Factory {
    /// A factory for a class found by `scan_file`.
    pub fn shared(descriptor: PluginDescriptor) -> Arc<dyn ProcessorFactory> {
        let info = descriptor.info();
        Arc::new(Self { descriptor, info })
    }
}

impl ProcessorFactory for Vst3Factory {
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
        ffi::instantiate(&self.descriptor, &self.info, state, setup)
    }
}
