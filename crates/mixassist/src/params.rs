//! Parameter lookups on built-in processors, by name.

use studio_control::config::{CATALOG_BLOCK_FRAMES, CATALOG_SAMPLE_RATE};
use studio_plugin::{
    ParamDescriptor, ProcessSetup, ProcessorConfig, ProcessorId, ProcessorState, Registry,
};

use crate::error::MixError;

/// Parameters of one processor kind.
pub(crate) struct Params {
    processor: &'static str,
    descriptors: Vec<ParamDescriptor>,
}

impl Params {
    /// The parameters of `processor`, or `None` when the registry lacks it.
    pub(crate) fn of(
        registry: &Registry,
        processor: &'static str,
    ) -> Result<Option<Self>, MixError> {
        let id = ProcessorId::new(processor);
        if registry.get(&id).is_none() {
            return Ok(None);
        }
        let config = ProcessorConfig {
            processor: id,
            state: ProcessorState::default(),
        };
        let setup = ProcessSetup {
            sample_rate: CATALOG_SAMPLE_RATE,
            max_block_frames: CATALOG_BLOCK_FRAMES,
        };
        let instance = registry
            .instantiate(&config, &setup)
            .map_err(|_| MixError::Processor(processor.to_owned()))?;
        Ok(Some(Self {
            processor,
            descriptors: instance.controller.params().to_vec(),
        }))
    }

    /// The parameter named `name`.
    pub(crate) fn named(&self, name: &str) -> Result<&ParamDescriptor, MixError> {
        self.descriptors
            .iter()
            .find(|descriptor| descriptor.name == name)
            .ok_or_else(|| MixError::MissingParam {
                processor: self.processor.to_owned(),
                name: name.to_owned(),
            })
    }

    /// Id of the parameter named `name`.
    pub(crate) fn id(&self, name: &str) -> Result<u32, MixError> {
        self.named(name).map(|descriptor| descriptor.id.0)
    }
}
