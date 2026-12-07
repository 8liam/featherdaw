//! Everything the audio thread owns.

use studio_core::{EngineCommand, EngineState, Garbage};

use crate::config::{COMMAND_QUEUE_CAPACITY, GARBAGE_QUEUE_CAPACITY};
use crate::handle::EngineHandle;

/// Renders the song one block at a time.
pub struct Renderer {
    _commands: rtrb::Consumer<EngineCommand>,
    _garbage: rtrb::Producer<Garbage>,
    state: triple_buffer::Input<EngineState>,
}

impl Renderer {
    /// Creates a renderer and the handle that controls it. Needs no device.
    pub fn new(_sample_rate: u32, _max_block_frames: usize) -> (Renderer, EngineHandle) {
        let (command_tx, command_rx) = rtrb::RingBuffer::new(COMMAND_QUEUE_CAPACITY);
        let (garbage_tx, garbage_rx) = rtrb::RingBuffer::new(GARBAGE_QUEUE_CAPACITY);
        let (state_in, state_out) = triple_buffer::triple_buffer(&EngineState::default());
        let renderer = Renderer {
            _commands: command_rx,
            _garbage: garbage_tx,
            state: state_in,
        };
        (
            renderer,
            EngineHandle::new(command_tx, state_out, garbage_rx),
        )
    }

    /// Fills `out` with interleaved stereo. The only function the callback calls.
    pub fn render(&mut self, out: &mut [f32]) {
        // STUB(A): drain commands, schedule notes, mix voices and publish state.
        out.fill(0.0);
        self.state.publish();
    }
}
