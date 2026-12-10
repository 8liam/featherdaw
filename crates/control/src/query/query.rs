//! Answers queries from the project model.

use studio_core::Project;

use super::types::Query;
use super::{detail, snapshot};
use crate::error::ControlError;
use crate::view::Response;

/// Answers one query. Never changes the project.
pub fn query(project: &Project, query: Query) -> Result<Response, ControlError> {
    Ok(match query {
        Query::Info => Response::Info(snapshot::info(project)),
        Query::Snapshot => Response::Snapshot(snapshot::snapshot(project)),
        Query::Pattern { pattern } => Response::Pattern(detail::pattern(project, pattern)?),
        Query::MixerTrack { track } => Response::MixerTrack(detail::mixer_track(project, track)?),
        Query::Automation { automation } => {
            Response::Automation(detail::automation(project, automation)?)
        }
    })
}
