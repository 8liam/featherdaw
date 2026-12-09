//! Factory, controller and registry types.

use std::sync::Arc;

use crate::error::PluginError;
use crate::param::{ParamDescriptor, ParamId};
use crate::processor::Processor;
use crate::state::{ProcessorId, ProcessorState, StateBlob};

/// Whether a processor makes sound from notes or changes audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProcessorKind {
    /// Plays notes on an instrument channel.
    Instrument,
    /// Processes audio in a mixer insert slot.
    Effect,
}

/// What the registry knows about a processor kind before creating one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessorInfo {
    /// Stable id saved in projects.
    pub id: ProcessorId,
    /// Display name.
    pub name: String,
    /// Maker, for hosted plugins.
    pub vendor: String,
    /// Instrument or effect.
    pub kind: ProcessorKind,
}

/// The UI-thread half of a processor instance: what the generic editor and
/// project saving need while the processor itself lives on the audio thread.
/// It mirrors the VST3 controller and the main-thread side of a CLAP plugin.
pub trait Controller {
    /// Every parameter, in display order.
    fn params(&self) -> &[ParamDescriptor];

    /// Text for a value. The default formats from the descriptor.
    fn format_value(&self, id: ParamId, value: f64) -> String {
        self.params()
            .iter()
            .find(|param| param.id == id)
            .map_or_else(|| value.to_string(), |param| param.format(value))
    }

    /// The processor's own data for saving, called before a project is saved.
    /// Built-ins keep everything in parameters and return an empty blob; a
    /// hosted plugin returns its state chunk.
    fn save_blob(&mut self) -> StateBlob {
        StateBlob::default()
    }
}

/// A new processor and its controller, created together.
pub struct ProcessorInstance {
    /// Moves to the audio thread after `prepare`.
    pub processor: Box<dyn Processor>,
    /// Stays on the UI thread.
    pub controller: Box<dyn Controller>,
}

/// Creates processors of one kind.
pub trait ProcessorFactory: Send + Sync {
    /// Id, name and kind.
    fn info(&self) -> &ProcessorInfo;

    /// Creates an instance restored from `state`: the blob is loaded, then the
    /// parameter values are applied. The host calls `prepare` afterwards.
    /// Called on the UI thread.
    fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError>;
}

/// Every processor kind the host can create, keyed by id.
#[derive(Clone, Default)]
pub struct Registry {
    pub(super) factories: Vec<Arc<dyn ProcessorFactory>>,
}
