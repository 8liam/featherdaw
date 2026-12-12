//! Errors of the reference tools.

use std::path::PathBuf;

/// Why an analysis, plan or comparison failed.
#[derive(Debug, thiserror::Error)]
pub enum ReferenceError {
    /// The audio file could not be read or analyzed.
    #[error("could not analyze {path}: {source}")]
    Analysis {
        /// File analyzed.
        path: PathBuf,
        /// Cause.
        source: studio_analysis::AnalysisError,
    },
    /// File metadata could not be read, or a temporary file failed.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// A rendered WAV file could not be read.
    #[error("could not read render: {0}")]
    Wav(#[from] hound::Error),
    /// A control command, check or render failed.
    #[error(transparent)]
    Control(#[from] studio_control::ControlError),
    /// Recording the plan failed.
    #[error(transparent)]
    Mix(#[from] studio_mixassist::MixError),
    /// A composing helper rejected its input.
    #[error("compose: {0}")]
    Compose(#[from] studio_compose::ComposeError),
    /// An override or option is invalid.
    #[error("invalid request: {0}")]
    Invalid(String),
    /// No palette preset fits a part.
    #[error("no factory preset for the {0} part")]
    NoPreset(&'static str),
    /// A command returned a different response than expected.
    #[error("unexpected response to {0}")]
    UnexpectedResponse(&'static str),
}
