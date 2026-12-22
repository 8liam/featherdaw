//! Engine errors.

/// Why the engine could not do something.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// No output device is available.
    #[error("no audio output device is available")]
    NoDevice,
    /// No output device has the requested name.
    #[error("no audio output device named \"{0}\"")]
    DeviceNotFound(String),
    /// The device cannot take 32-bit float audio.
    #[error("the audio device does not accept 32-bit float output")]
    UnsupportedFormat,
    /// The audio system refused an operation.
    #[error("audio device error: {0}")]
    Device(#[from] cpal::Error),
    /// Opening the device panicked.
    #[error("the audio system crashed: {0}")]
    Panicked(String),
    /// A WAV file could not be written.
    #[error("could not write the WAV file: {0}")]
    Wav(#[from] hound::Error),
    /// An offline render could not queue its setup.
    #[error("the engine command queue is full")]
    QueueFull,
}
