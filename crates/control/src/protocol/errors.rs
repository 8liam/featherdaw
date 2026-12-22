//! Mapping errors onto wire error codes.

use studio_core::EditError;
use studio_media::edit::AudioEditError;
use studio_media::pitch::PitchError;
use studio_project::ProjectError;

use super::types::{ErrorCode, Outcome, RequestId, ResponseEnvelope, WireError};
use crate::error::ControlError;
use crate::view::Response;

impl ControlError {
    /// Wire category of this error.
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Edit(error) => edit_code(error),
            Self::Invalid(_)
            | Self::NoPath
            | Self::NoRenderDir
            | Self::OutsideLibrary(_)
            | Self::WrongProcessorKind { .. } => ErrorCode::InvalidArgument,
            Self::Project(error) => project_code(error),
            Self::Library(_) | Self::Media(_) | Self::Analysis(_) | Self::Io { .. } => {
                ErrorCode::Io
            }
            Self::AudioEdit(error) | Self::Pitch(PitchError::Audio(error)) => {
                audio_edit_code(error)
            }
            Self::Pitch(_) => ErrorCode::InvalidArgument,
            Self::Engine(_) | Self::PluginCrashed { .. } => ErrorCode::Internal,
            Self::Paths(_) | Self::SocketPathTooLong(_) | Self::Unsaved | Self::UnsavedNew => {
                ErrorCode::Unavailable
            }
            Self::Json(_) | Self::ProtocolVersion { .. } | Self::LineTooLong(_) => {
                ErrorCode::Protocol
            }
            Self::NotFound { .. } | Self::UnknownProcessor(_) | Self::UnknownParam { .. } => {
                ErrorCode::NotFound
            }
            Self::LiveOnly => ErrorCode::LiveOnly,
        }
    }
}

fn audio_edit_code(error: &AudioEditError) -> ErrorCode {
    match error {
        AudioEditError::Media(_) | AudioEditError::Wav(_) => ErrorCode::Io,
        _ => ErrorCode::InvalidArgument,
    }
}

fn edit_code(error: &EditError) -> ErrorCode {
    match error {
        EditError::ChannelNotFound(_)
        | EditError::PatternNotFound(_)
        | EditError::TrackNotFound(_)
        | EditError::ClipNotFound(_)
        | EditError::NoteNotFound(_)
        | EditError::AutomationNotFound(_)
        | EditError::ControllerNotFound(_)
        | EditError::SampleNotFound(_)
        | EditError::EffectNotFound(_)
        | EditError::MixerTrackOutOfRange(_)
        | EditError::TakeGroupNotFound(_)
        | EditError::TakeNotFound(..)
        | EditError::NoProcessor(_) => ErrorCode::NotFound,
        _ => ErrorCode::InvalidArgument,
    }
}

fn project_code(error: &ProjectError) -> ErrorCode {
    match error {
        ProjectError::Edit(error) => edit_code(error),
        ProjectError::Io { .. } | ProjectError::Json { .. } | ProjectError::Preset { .. } => {
            ErrorCode::Io
        }
        ProjectError::Paths(_) => ErrorCode::Unavailable,
        ProjectError::Midi { .. }
        | ProjectError::Package { .. }
        | ProjectError::TemplateName(_) => ErrorCode::InvalidArgument,
        ProjectError::Zip { .. } => ErrorCode::Io,
        ProjectError::TemplateNotFound(_) => ErrorCode::NotFound,
        _ => ErrorCode::InvalidProject,
    }
}

impl From<&ControlError> for WireError {
    fn from(error: &ControlError) -> Self {
        Self {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

impl ResponseEnvelope {
    /// Wraps a handler result for request `id`.
    pub fn new(id: RequestId, result: Result<Response, ControlError>) -> Self {
        let result = match result {
            Ok(response) => Outcome::Ok(Box::new(response)),
            Err(error) => Outcome::Error(WireError::from(&error)),
        };
        Self { id, result }
    }
}
