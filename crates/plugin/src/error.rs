//! Error type of the plugin crate.

use crate::state::ProcessorId;

/// Why a processor could not be created or registered.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PluginError {
    /// No factory is registered under this id.
    #[error("no processor is registered as {0}")]
    UnknownProcessor(ProcessorId),
    /// A factory with this id is already registered.
    #[error("processor {0} is registered twice")]
    DuplicateProcessor(ProcessorId),
    /// The saved state could not be read by the processor.
    #[error("processor {id} rejected its saved state: {reason}")]
    InvalidState {
        /// Processor that rejected it.
        id: ProcessorId,
        /// What was wrong.
        reason: String,
    },
    /// The processor failed to start, for example a plugin binary failed to load.
    #[error("processor {id} could not be created: {reason}")]
    CreateFailed {
        /// Processor that failed.
        id: ProcessorId,
        /// What went wrong.
        reason: String,
    },
    /// The processor has no editor window of its own.
    #[error("this plugin has no editor window")]
    NoEditor,
    /// The plugin's editor window could not be opened.
    #[error("the plugin editor could not be opened: {0}")]
    Editor(String),
}
