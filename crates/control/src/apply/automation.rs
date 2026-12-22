//! Automation commands.

use studio_core::{
    AUTOMATION_LFO_MAX_CYCLES, Automation, AutomationField, AutomationId, AutomationPoint,
    AutomationTarget, Clip, ClipSource, DEFAULT_AUTOMATION_COLOR, Edit, EditError, LfoFill,
    LfoShape, PPQ, PatternId, Project, Tick, fill_lfo, ticks_per_bar,
};
use studio_plugin::ParamDescriptor;
use studio_project::automation_current;

use super::types::Built;
use super::validate;
use crate::command::{ClipPlacement, LfoFillSpec, LfoShapeSpec, PointSpec};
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

/// Points that hold `target`'s own value for a bar, or `None` when it has
/// none to read: a processor target without its parameter's descriptor.
pub(crate) fn current_points(
    project: &Project,
    target: AutomationTarget,
    param: Option<&ParamDescriptor>,
) -> Option<Vec<PointSpec>> {
    let value = automation_current(project, target, param)?;
    let point = |time| PointSpec {
        time,
        value,
        curve: None,
        tension: None,
    };
    Some(vec![
        point(Tick::ZERO),
        point(ticks_per_bar(project.time_signature)),
    ])
}

fn lfo_setting(name: &'static str, value: f64, min: f64, max: f64) -> Result<f64, Invalid> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(Invalid::LfoSetting {
            name,
            value,
            min,
            max,
        })
    }
}

/// Checks an LFO fill and draws it over `points`.
fn with_lfo(
    points: &[AutomationPoint],
    spec: LfoFillSpec,
) -> Result<Vec<AutomationPoint>, Invalid> {
    if spec.end <= spec.start {
        return Err(Invalid::EmptyRange {
            start: spec.start.0,
            end: spec.end.0,
        });
    }
    validate::song_end(spec.end, Tick::ZERO)?;
    let length = (spec.end.0 - spec.start.0) as f64 / f64::from(PPQ);
    let unit = |name, value: Option<f32>, default: f32| {
        lfo_setting(name, f64::from(value.unwrap_or(default)), 0.0, 1.0).map(|value| value as f32)
    };
    let lfo = LfoFill {
        shape: match spec.shape {
            LfoShapeSpec::Sine => LfoShape::Sine,
            LfoShapeSpec::Triangle => LfoShape::Triangle,
            LfoShapeSpec::Saw => LfoShape::Saw,
            LfoShapeSpec::Square => LfoShape::Square,
        },
        rate: lfo_setting(
            "rate",
            spec.rate,
            length / AUTOMATION_LFO_MAX_CYCLES,
            f64::from(u32::MAX),
        )?,
        amplitude: unit("amplitude", spec.amplitude, 1.0)?,
        center: unit("center", spec.center, 0.5)?,
        phase: lfo_setting("phase", spec.phase.unwrap_or(0.0), 0.0, 1.0)?,
        tension: validate::tension(spec.tension.unwrap_or(0.0))?,
    };
    Ok(fill_lfo(points, spec.start, spec.end, &lfo))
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
                .ok_or(
                    Invalid::NoSend {
                        track: track.0,
                        to: to.0,
                    }
                    .into(),
                )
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
    let current;
    let specs = if specs.is_empty() {
        current = current_points(project, target, None).ok_or(Invalid::TooFewPoints(0))?;
        &current
    } else {
        specs
    };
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
    lfo: Option<LfoFillSpec>,
) -> Result<Built, ControlError> {
    let automation = project
        .automation(id)
        .ok_or(EditError::AutomationNotFound(id))?;
    let mut points = if specs.is_empty() {
        if lfo.is_none() {
            return Err(Invalid::TooFewPoints(0).into());
        }
        automation.points.clone()
    } else {
        points_from(specs)?
    };
    if let Some(lfo) = lfo {
        points = with_lfo(&points, lfo)?;
    }
    let field = AutomationField::Points(points);
    Ok(Built::done(vec![Edit::SetAutomation { id, field }]))
}

pub(super) fn delete(project: &Project, id: AutomationId) -> Result<Built, ControlError> {
    project
        .automation(id)
        .ok_or(EditError::AutomationNotFound(id))?;
    Ok(Built::done(vec![Edit::RemoveAutomation { id }]))
}
