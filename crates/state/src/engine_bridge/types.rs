//! Engine bridge types.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use gpui::{Entity, Subscription, Task};
use studio_core::{AutomationTarget, EngineControl, EngineState, PlayMode, Tick};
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
    /// Control moves recorded during playback, while automation recording
    /// is on. Kept on the UI thread, so the audio thread never sees it.
    pub(crate) automation_capture: Option<Vec<AutomationCapture>>,
    /// Monitor routes last accepted by the engine.
    pub(crate) sent_monitor_routes: studio_core::MonitorRoutes,
    pub(crate) _poll: Option<Task<()>>,
    pub(crate) _subscriptions: [Subscription; 2],
}

/// One control move made while automation was being recorded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationCapture {
    /// The control.
    pub target: AutomationTarget,
    /// Song playhead when it moved.
    pub time: Tick,
    /// Its new plain value: gain, pan, BPM or parameter value.
    pub plain: f64,
}
