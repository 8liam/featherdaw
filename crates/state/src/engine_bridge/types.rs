//! Engine bridge types.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use gpui::{Entity, Subscription, Task};
use studio_core::{EngineControl, EngineState, PlayMode};
use studio_project::ProcessorHost;

use crate::project_store::ProjectStore;
use crate::workspace_state::WorkspaceState;

/// Sends commands to the engine and mirrors its state.
pub struct EngineBridge {
    pub(crate) engine: Option<Box<dyn EngineControl>>,
    pub(crate) state: EngineState,
    pub(crate) sample_rate: u32,
    /// Instances of the project's instruments and effects.
    pub(crate) processors: ProcessorHost,
    pub(crate) project: Entity<ProjectStore>,
    pub(crate) workspace: Entity<WorkspaceState>,
    /// The engine's song is out of date.
    pub(crate) song_dirty: bool,
    /// Play mode last accepted by the engine.
    pub(crate) sent_mode: Option<PlayMode>,
    /// Pattern index last accepted by the engine.
    pub(crate) sent_pattern: Option<u32>,
    pub(crate) device_error: Option<Arc<AtomicBool>>,
    /// Commands lost to a full queue.
    pub(crate) dropped: u64,
    pub(crate) last_drop_warning: Option<Instant>,
    pub(crate) _poll: Option<Task<()>>,
    pub(crate) _subscriptions: [Subscription; 2],
}
