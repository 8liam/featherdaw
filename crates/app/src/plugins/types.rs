//! Plugin library state.

use std::collections::HashMap;
use std::time::Instant;

use gpui::Task;
use studio_core::ProcessorKey;
use studio_hosting::PluginCatalog;
use studio_plugin::{ParamChange, ParamId, ProcessorId};

/// A plugin parameter change waiting to become an edit.
#[derive(Debug, Clone, Copy)]
pub(super) struct PendingChange {
    /// Latest plain value, if one arrived.
    pub(super) value: Option<f64>,
    /// Between a gesture's begin and end.
    pub(super) in_gesture: bool,
    /// When the value last changed.
    pub(super) changed: Instant,
}

/// Progress of the `FEATHERDAW_OPEN_PLUGIN` launch hook.
#[derive(Debug, Clone)]
pub(super) enum LaunchHook {
    /// Waiting for the plugin to be registered.
    Waiting(ProcessorId),
    /// Added; waiting for its instance, to open the editor with this title.
    Added(ProcessorKey, String),
}

/// Scanned plugins, and the tasks that scan and pump them.
pub(crate) struct PluginLibrary {
    pub(crate) catalog: PluginCatalog,
    pub(crate) scanning: bool,
    pub(super) pending: HashMap<(ProcessorKey, ParamId), PendingChange>,
    pub(super) changes: Vec<(ProcessorKey, ParamChange)>,
    /// Whether an editor was open at the last idle pass.
    pub(super) editors_open: bool,
    /// The processor whose own window had the keyboard at the last idle pass.
    pub(super) focused: Option<ProcessorKey>,
    pub(super) hook: Option<LaunchHook>,
    pub(super) _scan: Option<Task<()>>,
    pub(super) _idle: Option<Task<()>>,
}

/// Holds the library entity.
pub(crate) struct PluginLibraryGlobal(pub(crate) gpui::Entity<PluginLibrary>);

impl gpui::Global for PluginLibraryGlobal {}
