//! Command sending and state access.

use gpui::{Context, Entity, EventEmitter};
use studio_core::{EngineCommand, EngineControl, EngineState};

use super::config::DEFAULT_SAMPLE_RATE;
use super::types::EngineBridge;
use crate::project_store::ProjectStore;
use crate::types::EngineEvent;
use crate::workspace_state::WorkspaceState;

impl EventEmitter<EngineEvent> for EngineBridge {}

impl EngineBridge {
    /// Wraps an engine. `None` runs silently.
    pub fn new(
        engine: Option<Box<dyn EngineControl>>,
        _project: &Entity<ProjectStore>,
        _workspace: &Entity<WorkspaceState>,
        _cx: &mut Context<Self>,
    ) -> Self {
        // STUB(A): follow project changes, poll state and collect garbage.
        Self {
            engine,
            state: EngineState::default(),
            sample_rate: DEFAULT_SAMPLE_RATE,
        }
    }

    /// The last state read from the engine.
    pub fn state(&self) -> &EngineState {
        &self.state
    }

    /// Queues a command. It is dropped when there is no engine.
    pub fn send(&mut self, command: EngineCommand) {
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        if let Err(error) = engine.send(command) {
            // STUB(A): count failures and log at most once per second.
            tracing::warn!(%error, "engine command dropped");
        }
    }

    /// Rate samples must be decoded to.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}
