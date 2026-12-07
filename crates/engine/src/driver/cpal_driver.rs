//! cpal output stream.

use crate::error::EngineError;
use crate::handle::EngineHandle;
use crate::types::{DeviceInfo, EngineConfig};

/// A running output stream. Dropping it stops audio.
pub struct AudioEngine {
    _stream: cpal::Stream,
    sample_rate: u32,
}

impl AudioEngine {
    /// Opens the output device and starts rendering.
    pub fn start(_config: &EngineConfig) -> Result<(AudioEngine, EngineHandle), EngineError> {
        // STUB(A): build the cpal stream around Renderer::render. Under the
        // `alloc-check` feature, wrap the call in assert_no_alloc.
        Err(EngineError::NotImplemented)
    }

    /// Rate the stream runs at.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// The available output devices.
    pub fn output_devices() -> Result<Vec<DeviceInfo>, EngineError> {
        // STUB(A): enumerate cpal output devices.
        Ok(Vec::new())
    }
}
