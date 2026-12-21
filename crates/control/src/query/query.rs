//! Answers queries from the project model.

use studio_core::Project;

use super::types::Query;
use super::{detail, snapshot, stats};
use crate::error::ControlError;
use crate::hints::explain;
use crate::view::{ControllerLinkView, Response};

/// Answers one query. Never changes the project.
pub fn query(project: &Project, query: Query) -> Result<Response, ControlError> {
    read(project, query).map_err(|error| explain(project, error))
}

fn read(project: &Project, query: Query) -> Result<Response, ControlError> {
    Ok(match query {
        Query::Info => Response::Info(snapshot::info(project)),
        Query::Snapshot => Response::Snapshot(snapshot::snapshot(project)),
        Query::Pattern { pattern } => Response::Pattern(detail::pattern(project, pattern)?),
        Query::MixerTrack { track } => Response::MixerTrack(detail::mixer_track(project, track)?),
        Query::Automation { automation } => {
            Response::Automation(detail::automation(project, automation)?)
        }
        Query::PatternStats { pattern, drum_only } => {
            Response::PatternStats(stats::pattern_stats(project, pattern, drum_only)?)
        }
        Query::ControllerLinks => Response::ControllerLinks {
            links: project
                .controller_links
                .iter()
                .map(|link| ControllerLinkView {
                    cc: link.cc,
                    midi_channel: link.midi_channel,
                    source: link.source.into(),
                    target: link.target.into(),
                    min: link.min,
                    max: link.max,
                    curve: link.curve.into(),
                    pickup: link.pickup,
                    encoder: link.encoder.into(),
                    feedback: link.feedback,
                    target_exists: detail::link_target_exists(project, link.target),
                })
                .collect(),
        },
    })
}
