//! Engine errors.

/// Why the engine could not do something.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// No output device is available.
    #[error("no audio output device is available")]
    NoDevice,
    /// The feature has not been built yet.
    #[error("not implemented yet")]
    NotImplemented,
}
