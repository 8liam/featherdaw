//! Engine bridge types.

use studio_core::{EngineControl, EngineState};

/// Sends commands to the engine and mirrors its state.
pub struct EngineBridge {
    pub(crate) engine: Option<Box<dyn EngineControl>>,
    pub(crate) state: EngineState,
    pub(crate) sample_rate: u32,
}
