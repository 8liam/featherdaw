//! Registration and lookup of factories.

use std::sync::Arc;

use crate::error::PluginError;
use crate::param::ParamDescriptor;
use crate::processor::ProcessSetup;
use crate::state::{ProcessorConfig, ProcessorId};

use super::types::{ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind, Registry};

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// A registry holding every built-in processor.
    pub fn with_builtins() -> Self {
        let mut registry = Self::new();
        for factory in crate::builtin::factories() {
            // Built-in ids are distinct constants.
            let _ = registry.register(factory);
        }
        registry
    }

    /// Adds a factory. Ids must be unique.
    pub fn register(&mut self, factory: Arc<dyn ProcessorFactory>) -> Result<(), PluginError> {
        let id = &factory.info().id;
        if self.get(id).is_some() {
            return Err(PluginError::DuplicateProcessor(id.clone()));
        }
        self.factories.push(factory);
        Ok(())
    }

    /// The factory registered under `id`.
    pub fn get(&self, id: &ProcessorId) -> Option<&dyn ProcessorFactory> {
        self.factories
            .iter()
            .find(|factory| factory.info().id == *id)
            .map(AsRef::as_ref)
    }

    /// Every registered kind, in registration order.
    pub fn list(&self) -> impl Iterator<Item = &ProcessorInfo> {
        self.factories.iter().map(|factory| factory.info())
    }

    /// Registered kinds of one sort, in registration order.
    pub fn list_kind(&self, kind: ProcessorKind) -> impl Iterator<Item = &ProcessorInfo> {
        self.list().filter(move |info| info.kind == kind)
    }

    /// Creates and prepares an instance from saved configuration. Call on the
    /// UI thread.
    pub fn instantiate(
        &self,
        config: &ProcessorConfig,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        let factory = self
            .get(&config.processor)
            .ok_or_else(|| PluginError::UnknownProcessor(config.processor.clone()))?;
        if self.sandboxes(config) {
            factory.create_sandboxed(&config.state, setup)
        } else {
            factory.create_in(self, &config.state, setup)
        }
    }

    /// The parameters of `config`, as an instance made for `setup` lists them.
    /// Creates one only for a state it has not seen lately. Call on the UI
    /// thread.
    pub fn params(
        &self,
        config: &ProcessorConfig,
        setup: &ProcessSetup,
    ) -> Result<Arc<[ParamDescriptor]>, PluginError> {
        self.lists.get_or_read(config, setup, || {
            let instance = self.instantiate(config, setup)?;
            Ok(Arc::from(instance.controller.params()))
        })
    }

    /// Sets whether plugins without a sandbox setting of their own run in a
    /// helper process. Off in a new registry.
    pub fn set_sandbox_default(&mut self, on: bool) {
        self.sandbox_default = on;
    }

    /// Whether plugins without a setting of their own run in a helper process.
    pub fn sandbox_default(&self) -> bool {
        self.sandbox_default
    }

    /// Whether `instantiate` runs `config` in a helper process. Always false
    /// for built-ins and on platforms without the sandbox.
    pub fn sandboxes(&self, config: &ProcessorConfig) -> bool {
        config.sandbox.unwrap_or(self.sandbox_default)
            && self
                .get(&config.processor)
                .is_some_and(ProcessorFactory::can_sandbox)
    }
}
