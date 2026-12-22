//! What an output backend and the engine exchange.

use std::time::Instant;

use crate::error::EngineError;
use crate::types::{DeviceInfo, EngineConfig};

/// The format a backend opened its device with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    /// Frames per second.
    pub sample_rate: u32,
    /// Interleaved channels of every buffer.
    pub channels: usize,
    /// Name of the device, when it reports one.
    pub device_name: Option<String>,
}

/// Something that happened to a running stream besides asking for audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamEvent {
    /// The device is gone. The stream plays nothing more.
    DeviceLost,
    /// The device changed its rate or format. The stream has to be reopened.
    FormatChanged,
    /// The system moved the stream to another device. It keeps running.
    Rerouted,
    /// The device ran out of audio.
    Xrun,
}

/// Why a stream has to be replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamFault {
    /// The device changed its rate or format.
    FormatChanged = 1,
    /// The device stopped asking for audio without saying why.
    Stalled = 2,
    /// The device is gone.
    DeviceLost = 3,
    /// The renderer panicked. The stream plays silence.
    Panicked = 4,
}

/// Fills an interleaved buffer that is heard at the given time.
pub type RenderCallback = Box<dyn FnMut(&mut [f32], Instant) + Send>;

/// What a backend calls while a stream runs.
pub struct StreamCallbacks {
    /// Called on the audio thread. Never unwinds.
    pub render: RenderCallback,
    /// Takes stream events, from any thread. Never blocks or allocates.
    pub event: Box<dyn FnMut(StreamEvent) + Send>,
}

/// Makes the callbacks once the format is known.
pub type Connect<'a> = Box<dyn FnOnce(&StreamFormat) -> StreamCallbacks + 'a>;

/// A running stream. Dropping it stops the stream and drops its callbacks.
pub type OutputStream = Box<dyn Send>;

/// Opens output devices. The app uses `CpalBackend`; tests use a fake one.
pub trait OutputBackend: Send + Sync {
    /// Opens the device `config` names, connects the callbacks and starts it.
    fn open(
        &self,
        config: &EngineConfig,
        connect: Connect<'_>,
    ) -> Result<OutputStream, EngineError>;

    /// The available output devices.
    fn devices(&self) -> Result<Vec<DeviceInfo>, EngineError>;
}
