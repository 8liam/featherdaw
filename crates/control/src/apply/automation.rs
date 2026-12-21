//! Automation commands.

use studio_core::{
    Automation, AutomationField, AutomationId, AutomationPoint, AutomationTarget, Clip, ClipSource,
    DEFAULT_AUTOMATION_COLOR, Edit, EditError, PatternId, Project, Tick,
};

use super::types::Built;
use super::validate;
use crate::command::{ClipPlacement, PointSpec};
use crate::config::{DEFAULT_AUTOMATION_NAME, MIN_AUTOMATION_POINTS, POINTS_FIELD};
use crate::error::{ControlError, Invalid};
use crate::model::AutomationTargetSpec;
use crate::view::Response;

/// Checks and sorts points. The last point must be after zero so a clip
/// made from them has a length.
fn points_from(specs: &[PointSpec]) -> Result<Vec<AutomationPoint>, Invalid> {
    let mut points = specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let point = || -> Result<AutomationPoint, Invalid> {
                Ok(AutomationPoint {
                    time: spec.time,
                    value: validate::point_value(spec.value)?,
                    shape: spec.curve.unwrap_or_default().into(),
                    tension: validate::tension(spec.tension.unwrap_or(0.0))?,
                })
            };
            point().map_err(|error| error.at(POINTS_FIELD, index))
        })
        .collect::<Result<Vec<_>, Invalid>>()?;
    points.sort_by_key(|point| point.time);
    let last = points.last().map_or(Tick::ZERO, |point| point.time);
    if points.len() < MIN_AUTOMATION_POINTS || last == Tick::ZERO {
        return Err(Invalid::TooFewPoints(points.len()));
    }
    validate::song_end(last, Tick::ZERO)
        .map_err(|error| error.at(POINTS_FIELD, specs.len() - 1))?;
    Ok(points)
}

pub(super) fn check_target(
    project: &Project,
    target: AutomationTarget,
) -> Result<(), ControlError> {
    match target {
        AutomationTarget::Channel { channel, .. } => {
            validate::channel(project, channel).map(|_| ())
        }
        AutomationTarget::MixerTrack { track, .. } => validate::mixer_track(project, track),
        AutomationTarget::SendLevel { track, to } => {
            validate::mixer_track(project, track)?;
            validate::mixer_track(project, to)?;
            project
                .mixer_track(track)
                .is_some_and(|strip| strip.sends.iter().any(|send| send.to == to))
                .then_some(())
                .ok_or(EditError::InvalidSend(track).into())
        }
        AutomationTarget::EffectSlot { slot, .. } => project
            .effect(slot)
            .map(|_| ())
            .ok_or(EditError::EffectNotFound(slot).into()),
        AutomationTarget::Processor { owner, .. } => project
            .processor(owner)
            .map(|_| ())
            .ok_or(EditError::NoProcessor(owner).into()),
        AutomationTarget::Tempo => Ok(()),
    }
}

pub(super) fn create(
    project: &mut Project,
    name: Option<String>,
    target: AutomationTargetSpec,
    specs: &[PointSpec],
    place: Option<ClipPlacement>,
    pattern: Option<PatternId>,
) -> Result<Built, ControlError> {
    let target = AutomationTarget::from(target);
    check_target(project, target)?;
    let points = points_from(specs)?;
    let length = points.last().map_or(Tick::ZERO, |point| point.time);
    if let Some(place) = place {
        validate::track(project, place.track)?;
        validate::song_end(place.start, length)?;
    }
    if let Some(pattern) = pattern {
        if place.is_some() {
            return Err(Invalid::PatternEnvelopeClip.into());
        }
        validate::pattern(project, pattern)?;
    }
    let id = project.allocate_automation_id();
    let automation = Automation {
        id,
        name: name.unwrap_or_else(|| DEFAULT_AUTOMATION_NAME.to_owned()),
        color: DEFAULT_AUTOMATION_COLOR,
        target,
        points,
        pattern,
    };
    let mut edits = vec![Edit::AddAutomation {
        automation,
        index: project.automation.len(),
    }];
    let clip = place.map(|place| Clip {
        id: project.allocate_clip_id(),
        track: place.track,
        start: place.start,
        length,
        source: ClipSource::Automation {
            automation: id,
            offset: Tick::ZERO,
        },
        muted: false,
    });
    let clip_id = clip.map(|clip| clip.id);
    edits.extend(clip.map(|clip| Edit::AddClips { clips: vec![clip] }));
    let response = Response::AutomationCreated {
        automation: id,
        clip: clip_id,
    };
    Ok(Built::new(edits, response))
}

pub(super) fn set_points(
    project: &Project,
    id: AutomationId,
    specs: &[PointSpec],
) -> Result<Built, ControlError> {
    project
        .automation(id)
        .ok_or(EditError::AutomationNotFound(id))?;
    let field = AutomationField::Points(points_from(specs)?);
    Ok(Built::done(vec![Edit::SetAutomation { id, field }]))
}

pub(super) fn delete(project: &Project, id: AutomationId) -> Result<Built, ControlError> {
    project
        .automation(id)
        .ok_or(EditError::AutomationNotFound(id))?;
    Ok(Built::done(vec![Edit::RemoveAutomation { id }]))
}
