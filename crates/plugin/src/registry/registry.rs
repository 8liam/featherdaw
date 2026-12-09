//! Registration and lookup of factories.

use std::sync::Arc;

use crate::error::PluginError;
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
        let mut instance = factory.create(&config.state)?;
        instance.processor.prepare(setup);
        Ok(instance)
    }
}
