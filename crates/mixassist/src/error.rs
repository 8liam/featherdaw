//! Errors of the mix assistant and set builder.

use std::path::PathBuf;

/// Why a plan, build or render failed.
#[derive(Debug, thiserror::Error)]
pub enum MixError {
    /// A control command, query or render failed.
    #[error(transparent)]
    Control(#[from] studio_control::ControlError),
    /// An audio file could not be analyzed.
    #[error("could not analyze {path}: {source}")]
    Analysis {
        /// File analyzed.
        path: PathBuf,
        /// Cause.
        source: studio_analysis::AnalysisError,
    },
    /// A temporary folder could not be made.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// A rendered WAV file could not be read.
    #[error("could not read render: {0}")]
    Wav(#[from] hound::Error),
    /// A set needs at least one track.
    #[error("the set has no tracks")]
    NoTracks,
    /// Not enough unused mixer inserts.
    #[error("needs {needed} unused mixer inserts, the project has {free}")]
    NoFreeInserts {
        /// Inserts needed.
        needed: usize,
        /// Inserts free.
        free: usize,
    },
    /// A built-in processor lacks a parameter this crate relies on.
    #[error("processor {processor} has no parameter named {name}")]
    MissingParam {
        /// Processor id.
        processor: String,
        /// Parameter name.
        name: String,
    },
    /// A processor could not be created.
    #[error("processor {0} could not be created")]
    Processor(String),
    /// A command returned a different response kind than expected.
    #[error("unexpected response to {0}")]
    UnexpectedResponse(&'static str),
    /// The request is invalid.
    #[error("invalid request: {0}")]
    Invalid(&'static str),
}
