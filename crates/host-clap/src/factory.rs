//! One factory per scanned CLAP plugin class.

use std::sync::Arc;

use studio_host_common::PluginDescriptor;
use studio_plugin::{
    PluginError, ProcessSetup, ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorState,
};

use crate::config::FALLBACK_SETUP;
use crate::controller;

/// Creates instances of one CLAP plugin. The plugin file is only loaded when
/// an instance is created.
pub struct ClapFactory {
    descriptor: PluginDescriptor,
    info: ProcessorInfo,
}

impl ClapFactory {
    /// A factory for a plugin found by `scan_file`.
    pub fn shared(descriptor: PluginDescriptor) -> Arc<dyn ProcessorFactory> {
        let info = descriptor.info();
        Arc::new(Self { descriptor, info })
    }
}

impl ProcessorFactory for ClapFactory {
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
        controller::instantiate(&self.descriptor, &self.info, state, setup)
    }
}
