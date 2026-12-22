//! Processor host types.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use studio_core::ProcessorKey;
use studio_plugin::{
    Controller, ParamDescriptor, PluginError, ProcessSetup, ProcessorConfig, ProcessorId, Registry,
    StateBlob,
};

/// The engine slot of every processor instance, keyed by its owner, with the
/// parameter list of each instance that could be created.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcessorSlots {
    pub(crate) slots: HashMap<ProcessorKey, u32>,
    pub(crate) params: HashMap<ProcessorKey, Arc<[ParamDescriptor]>>,
}

/// One project processor as the engine has it.
pub(crate) struct Live {
    pub(crate) slot: u32,
    /// The configuration the engine's instance reflects.
    pub(crate) config: ProcessorConfig,
    /// `None` when the instance could not be created.
    pub(crate) controller: Option<Box<dyn Controller>>,
    pub(crate) error: Option<PluginError>,
    /// State saved from an instance that `reinstall_all` dropped, so the new
    /// instance continues where it left off instead of at the last project
    /// save. Used only while the project still has the same processor.
    pub(crate) carried: Option<Carried>,
    /// Whether the instance was created in a helper process.
    pub(crate) sandboxed: bool,
}

/// A dropped instance's own state, waiting for the instance that replaces it.
pub(crate) struct Carried {
    /// Processor kind the state belongs to.
    pub(crate) processor: ProcessorId,
    /// The project's blob when the state was saved.
    pub(crate) project_blob: StateBlob,
    /// What the instance saved.
    pub(crate) blob: StateBlob,
}

/// Creates processor instances on the UI thread and works out the engine
/// commands that bring the engine's instances in line with a project.
///
/// Instances are keyed by their owner (channel or effect slot id), so edits
/// and reorders keep them, with their voices and tails, alive. A changed
/// processor kind or blob replaces the instance; changed parameters are sent
/// as live parameter commands. Undo, redo and project loads go the same way.
pub struct ProcessorHost {
    pub(crate) registry: Arc<Registry>,
    pub(crate) setup: ProcessSetup,
    pub(crate) live: HashMap<ProcessorKey, Live>,
    /// Unused engine slots, oldest freed first so a slot is not reused while
    /// the engine's previous song may still point at it.
    pub(crate) free: VecDeque<u32>,
    /// Slots whose `RemoveProcessor` may not have reached the engine. `sync`
    /// sends it again until `confirm_delivered`, and only then are they free.
    pub(crate) removing: Vec<u32>,
    pub(crate) slots: ProcessorSlots,
    /// Whether an instance waits for its file's analysis, as
    /// `defer_analysis` asks, rather than `sync` doing it.
    pub(crate) deferring: bool,
    /// The files the last `sync` left instances waiting for.
    pub(crate) pending: Vec<PathBuf>,
}
