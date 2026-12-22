//! The two factories: Weave for mixer tracks, Weave Synth for channels.

use super::config::*;
use super::controller::create;
use crate::builtin::effect::VENDOR;
use crate::error::PluginError;
use crate::processor::ProcessSetup;
use crate::registry::{
    ProcessorFactory, ProcessorInfo, ProcessorInstance, ProcessorKind, Registry,
};
use crate::state::{ProcessorId, ProcessorState};

/// Creates chain processors. Their nodes come from the registry that creates
/// the chain, or from the built-ins without one.
pub(in crate::builtin) struct WeaveFactory {
    info: ProcessorInfo,
}

fn factory(id: &str, name: &str, kind: ProcessorKind) -> WeaveFactory {
    WeaveFactory {
        info: ProcessorInfo {
            id: ProcessorId::new(id),
            name: name.to_owned(),
            vendor: VENDOR.to_owned(),
            kind,
        },
    }
}

/// Weave, the effect.
pub(in crate::builtin) fn effect_factory() -> WeaveFactory {
    factory(WEAVE_ID, WEAVE_NAME, ProcessorKind::Effect)
}

/// Weave Synth, the instrument.
pub(in crate::builtin) fn synth_factory() -> WeaveFactory {
    factory(WEAVE_SYNTH_ID, WEAVE_SYNTH_NAME, ProcessorKind::Instrument)
}

impl ProcessorFactory for WeaveFactory {
    fn info(&self) -> &ProcessorInfo {
        &self.info
    }

    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
        let setup = ProcessSetup {
            sample_rate: DEFAULT_RATE,
            max_block_frames: DEFAULT_BLOCK,
        };
        self.create_in(&Registry::with_builtins(), state, &setup)
    }

    fn create_in(
        &self,
        registry: &Registry,
        state: &ProcessorState,
        setup: &ProcessSetup,
    ) -> Result<ProcessorInstance, PluginError> {
        create(&self.info.id, registry, state, setup)
    }
}
