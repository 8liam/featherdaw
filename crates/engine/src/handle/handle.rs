//! The UI thread's end of the rings.

use studio_core::{EngineCommand, EngineControl, EngineSendError, EngineState, Garbage};

/// Sends commands to a `Renderer` and reads back its state.
pub struct EngineHandle {
    commands: rtrb::Producer<EngineCommand>,
    state: triple_buffer::Output<EngineState>,
    garbage: rtrb::Consumer<Garbage>,
}

impl EngineHandle {
    pub(crate) fn new(
        commands: rtrb::Producer<EngineCommand>,
        state: triple_buffer::Output<EngineState>,
        garbage: rtrb::Consumer<Garbage>,
    ) -> Self {
        // STUB(A): add the device error flag.
        Self {
            commands,
            state,
            garbage,
        }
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
