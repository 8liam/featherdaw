//! The UI thread's end of the rings.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use studio_core::{EngineCommand, EngineControl, EngineSendError, EngineState, Garbage};

/// Sends commands to a `Renderer` and reads back its state.
pub struct EngineHandle {
    commands: rtrb::Producer<EngineCommand>,
    state: triple_buffer::Output<EngineState>,
    garbage: rtrb::Consumer<Garbage>,
    device_error: Arc<AtomicBool>,
}

impl EngineHandle {
    pub(crate) fn new(
        commands: rtrb::Producer<EngineCommand>,
        state: triple_buffer::Output<EngineState>,
        garbage: rtrb::Consumer<Garbage>,
    ) -> Self {
        Self {
            commands,
            state,
            garbage,
            device_error: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Set by the audio driver when the output device fails. The reader clears it.
    pub fn device_error_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.device_error)
    }
}

impl EngineControl for EngineHandle {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        self.commands
            .push(command)
            .map_err(|_| EngineSendError::QueueFull)
    }

    fn latest_state(&mut self) -> &EngineState {
        self.state.read()
    }

    fn collect_garbage(&mut self) -> usize {
        std::iter::from_fn(|| self.garbage.pop().ok()).count()
    }
}
