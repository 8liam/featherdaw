//! The UI thread's end of the rings.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use studio_core::{EngineCommand, EngineControl, EngineSendError, EngineState, Garbage};

use crate::driver::StreamSignals;
use crate::mixer::delay::DelayFeeder;

/// Sends commands to a `Renderer` and reads back its state.
pub struct EngineHandle {
    commands: rtrb::Producer<EngineCommand>,
    state: triple_buffer::Output<EngineState>,
    garbage: rtrb::Consumer<Garbage>,
    delays: DelayFeeder,
    signals: Arc<StreamSignals>,
    non_finite_output: Arc<AtomicBool>,
    non_finite_reported: bool,
}

impl EngineHandle {
    pub(crate) fn new(
        commands: rtrb::Producer<EngineCommand>,
        state: triple_buffer::Output<EngineState>,
        garbage: rtrb::Consumer<Garbage>,
        delays: DelayFeeder,
        non_finite_output: Arc<AtomicBool>,
        signals: Arc<StreamSignals>,
    ) -> Self {
        Self {
            commands,
            state,
            garbage,
            delays,
            signals,
            non_finite_output,
            non_finite_reported: false,
        }
    }

    /// Raised by the audio driver when something happens to the stream.
    pub fn signals(&self) -> Arc<StreamSignals> {
        Arc::clone(&self.signals)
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

    /// Also frees delay line memory the audio thread let go of, and
    /// allocates the size it asks for. Neither counts as garbage.
    fn collect_garbage(&mut self) -> usize {
        self.delays.service();
        if !self.non_finite_reported && self.non_finite_output.load(Ordering::Relaxed) {
            tracing::warn!("replaced non-finite processor output with silence");
            self.non_finite_reported = true;
        }
        std::iter::from_fn(|| self.garbage.pop().ok()).count()
    }
}
