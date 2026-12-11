//! Internal controller commands: peak, envelope, keyboard, formula and X-Y.

use studio_core::{
    AutomationPoint, AutomationTarget, Controller, ControllerField, ControllerId, ControllerKind,
    ControllerKindTag, Edit, EditError, EnvelopeSettings, FormulaSettings, KeyboardSettings,
    LFO_AMOUNT_RANGE, LFO_SPEED_RANGE_HZ, LFO_SYNC_RANGE_BEATS, LINK_CURVE_RANGE, LINK_VALUE_RANGE,
    Lfo, LfoShape, MAX_ENVELOPE_CONTROLLER_POINTS, MAX_ENVELOPE_CONTROLLER_TICKS,
    MAX_PEAK_CONTROLLER_TARGETS, MixerTrackIndex, PEAK_TENSION_RANGE, PEAK_TIME_RANGE_MS,
    PEAK_VOLUME_RANGE, PeakSettings, Project, TargetLink, Tick, XySettings, parse_formula,
};

use super::automation::check_target;
use super::types::Built;
use super::validate;
use crate::command::{
    ControllerKindSpec, ControllerLinkSpec, ControllerSetting, LfoShapeSpec, LfoSpec,
    PeakControllerSetting, PointSpec,
};
use crate::config::POINTS_FIELD;
use crate::error::{ControlError, Invalid};
use crate::model::AutomationTargetSpec;
use crate::view::Response;

fn in_range(name: &'static str, value: f32, (min, max): (f32, f32)) -> Result<f32, Invalid> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(Invalid::PeakSetting {
            name,
            value,
            min,
            max,
        })
    }
}

fn controller(project: &Project, id: ControllerId) -> Result<&Controller, ControlError> {
    project
        .controller(id)
        .ok_or_else(|| EditError::ControllerNotFound(id).into())
}

fn targets_field(id: ControllerId, targets: Vec<TargetLink>) -> Built {
    Built::done(vec![Edit::SetController {
        id,
        field: ControllerField::Targets(targets),
    }])
}

fn kind_name(tag: ControllerKindTag) -> &'static str {
    match tag {
        ControllerKindTag::Peak => "peak",
        ControllerKindTag::Envelope => "envelope",
        ControllerKindTag::Keyboard => "keyboard",
        ControllerKindTag::Formula => "formula",
        ControllerKindTag::Xy => "xy",
    }
}

/// A checked link of a controller of kind `tag`.
fn link_from(
    project: &Project,
    tag: ControllerKindTag,
    spec: ControllerLinkSpec,
) -> Result<TargetLink, ControlError> {
    let target = AutomationTarget::from(spec.target);
    check_target(project, target)?;
    if spec.output >= tag.outputs() {
        return Err(Invalid::ControllerOutput {
            output: spec.output,
            outputs: tag.outputs(),
        }
        .into());
    }
    Ok(TargetLink {
        output: spec.output,
        target,
        min: in_range("min", spec.min.unwrap_or(0.0), LINK_VALUE_RANGE)?,
        max: in_range("max", spec.max.unwrap_or(1.0), LINK_VALUE_RANGE)?,
        curve: in_range("curve", spec.curve.unwrap_or(0.0), LINK_CURVE_RANGE)?,
    })
}

fn kind_from(project: &Project, spec: ControllerKindSpec) -> Result<ControllerKind, ControlError> {
    Ok(match spec {
        ControllerKindSpec::Peak { source } => {
            validate::mixer_track(project, source)?;
            ControllerKind::Peak(PeakSettings::new(source))
        }
        ControllerKindSpec::Envelope { channel } => {
            validate::channel(project, channel)?;
            ControllerKind::Envelope(EnvelopeSettings::new(channel))
        }
        ControllerKindSpec::Keyboard { channel } => {
            validate::channel(project, channel)?;
            ControllerKind::Keyboard(KeyboardSettings::new(channel))
        }
        ControllerKindSpec::Formula { expression } => {
            let mut formula = FormulaSettings::default();
            if let Some(expression) = expression {
                parse_formula(&expression).map_err(Invalid::from)?;
                formula.expression = expression;
            }
            ControllerKind::Formula(formula)
        }
        ControllerKindSpec::Xy => ControllerKind::Xy(XySettings::default()),
    })
}

fn add(
    project: &mut Project,
    kind: ControllerKind,
    name: Option<String>,
    targets: Vec<ControllerLinkSpec>,
) -> Result<Built, ControlError> {
    let tag = kind.tag();
    let mut linked: Vec<TargetLink> = Vec::with_capacity(targets.len());
    for spec in targets {
        let link = link_from(project, tag, spec)?;
        if !linked.iter().any(|other| other.target == link.target) {
            linked.push(link);
        }
    }
    validate::count(linked.len(), MAX_PEAK_CONTROLLER_TARGETS)?;
    let name = name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            format!(
                "{} {}",
                tag.default_name(),
                project.controllers.len().saturating_add(1)
            )
        });
    let id = project.allocate_controller_id();
    let mut controller = Controller::new(id, name, kind);
    controller.targets = linked;
    let edits = vec![Edit::AddController {
        controller,
        index: project.controllers.len(),
    }];
    let response = if tag == ControllerKindTag::Peak {
        Response::PeakControllerCreated { controller: id }
    } else {
        Response::ControllerCreated { controller: id }
    };
    Ok(Built::new(edits, response))
}

pub(super) fn create(
    project: &mut Project,
    source: MixerTrackIndex,
    name: Option<String>,
    targets: Vec<AutomationTargetSpec>,
) -> Result<Built, ControlError> {
    let kind = kind_from(project, ControllerKindSpec::Peak { source })?;
    let links = targets.into_iter().map(full_link).collect();
    add(project, kind, name, links)
}

pub(super) fn create_internal(
    project: &mut Project,
    kind: ControllerKindSpec,
    name: Option<String>,
    targets: Vec<ControllerLinkSpec>,
) -> Result<Built, ControlError> {
    let kind = kind_from(project, kind)?;
    add(project, kind, name, targets)
}

pub(super) fn set(
    project: &Project,
    id: ControllerId,
    setting: PeakControllerSetting,
) -> Result<Built, ControlError> {
    controller(project, id)?;
    let field = match setting {
        PeakControllerSetting::Name(name) => ControllerField::Name(name.trim().to_owned()),
        PeakControllerSetting::Source(source) => {
            validate::mixer_track(project, source)?;
            ControllerField::Source(source)
        }
        PeakControllerSetting::Base(value) => {
            ControllerField::Base(in_range("base", value, LINK_VALUE_RANGE)?)
        }
        PeakControllerSetting::Volume(value) => {
            ControllerField::Volume(in_range("volume", value, PEAK_VOLUME_RANGE)?)
        }
        PeakControllerSetting::Tension(value) => {
            ControllerField::Tension(in_range("tension", value, PEAK_TENSION_RANGE)?)
        }
        PeakControllerSetting::AttackMs(value) => {
            ControllerField::AttackMs(in_range("attack_ms", value, PEAK_TIME_RANGE_MS)?)
        }
        PeakControllerSetting::ReleaseMs(value) => {
            ControllerField::ReleaseMs(in_range("release_ms", value, PEAK_TIME_RANGE_MS)?)
        }
    };
    Ok(Built::done(vec![Edit::SetController { id, field }]))
}

fn lfo_from(spec: LfoSpec) -> Result<Lfo, Invalid> {
    Ok(Lfo {
        shape: match spec.shape {
            LfoShapeSpec::Sine => LfoShape::Sine,
            LfoShapeSpec::Triangle => LfoShape::Triangle,
            LfoShapeSpec::Saw => LfoShape::Saw,
            LfoShapeSpec::Square => LfoShape::Square,
        },
        speed_hz: in_range(
            "lfo speed_hz",
            spec.speed_hz.unwrap_or(Lfo::default().speed_hz),
            LFO_SPEED_RANGE_HZ,
        )?,
        sync_beats: spec
            .sync_beats
            .map(|beats| in_range("lfo sync_beats", beats, LFO_SYNC_RANGE_BEATS))
            .transpose()?,
        amount: in_range("lfo amount", spec.amount, LFO_AMOUNT_RANGE)?,
    })
}

/// Checks and sorts envelope controller points.
fn envelope_points(specs: &[PointSpec]) -> Result<Vec<AutomationPoint>, Invalid> {
    validate::count(specs.len(), MAX_ENVELOPE_CONTROLLER_POINTS)?;
    if specs.is_empty() {
        return Err(Invalid::TooFewPoints(0));
    }
    let mut points = specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let point = || -> Result<AutomationPoint, Invalid> {
                if spec.time > Tick(MAX_ENVELOPE_CONTROLLER_TICKS) {
                    return Err(Invalid::EnvelopeTime(spec.time.0));
                }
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
    Ok(points)
}

fn setting_name(setting: &ControllerSetting) -> &'static str {
    match setting {
        ControllerSetting::Name(_) => "name",
        ControllerSetting::Lfo(_) => "lfo",
        ControllerSetting::Channel(_) => "channel",
        ControllerSetting::Points(_) => "points",
        ControllerSetting::Sustain(_) => "sustain",
        ControllerSetting::KeyLow(_) => "key_low",
        ControllerSetting::KeyHigh(_) => "key_high",
        ControllerSetting::Expression(_) => "expression",
        ControllerSetting::A(_) => "a",
        ControllerSetting::B(_) => "b",
        ControllerSetting::C(_) => "c",
        ControllerSetting::X(_) => "x",
        ControllerSetting::Y(_) => "y",
    }
}

/// The kind after one setting, or why it does not apply.
fn changed_kind(
    project: &Project,
    kind: &ControllerKind,
    setting: ControllerSetting,
) -> Result<ControllerKind, ControlError> {
    let wrong = |setting: &ControllerSetting| -> ControlError {
        Invalid::ControllerSetting {
            setting: setting_name(setting),
            kind: kind_name(kind.tag()),
        }
        .into()
    };
    let mut next = kind.clone();
    match (&mut next, setting) {
        (
            ControllerKind::Envelope(EnvelopeSettings { channel, .. })
            | ControllerKind::Keyboard(KeyboardSettings { channel, .. }),
            ControllerSetting::Channel(value),
        ) => {
            validate::channel(project, value)?;
            *channel = value;
        }
        (ControllerKind::Envelope(envelope), ControllerSetting::Points(specs)) => {
            envelope.points = envelope_points(&specs)?;
            if envelope
                .sustain
                .is_some_and(|index| usize::from(index) >= envelope.points.len())
            {
                envelope.sustain = None;
            }
        }
        (ControllerKind::Envelope(envelope), ControllerSetting::Sustain(value)) => {
            if let Some(index) = value
                && usize::from(index) >= envelope.points.len()
            {
                return Err(Invalid::SustainPoint(index).into());
            }
            envelope.sustain = value;
        }
        (ControllerKind::Keyboard(keyboard), ControllerSetting::KeyLow(value)) => {
            keyboard.key_low = validate::key(value)?;
        }
        (ControllerKind::Keyboard(keyboard), ControllerSetting::KeyHigh(value)) => {
            keyboard.key_high = validate::key(value)?;
        }
        (ControllerKind::Formula(formula), ControllerSetting::Expression(expression)) => {
            parse_formula(&expression).map_err(Invalid::from)?;
            formula.expression = expression;
        }
        (ControllerKind::Formula(formula), ControllerSetting::A(value)) => {
            formula.a = in_range("a", value, LINK_VALUE_RANGE)?;
        }
        (ControllerKind::Formula(formula), ControllerSetting::B(value)) => {
            formula.b = in_range("b", value, LINK_VALUE_RANGE)?;
        }
        (ControllerKind::Formula(formula), ControllerSetting::C(value)) => {
            formula.c = in_range("c", value, LINK_VALUE_RANGE)?;
        }
        (ControllerKind::Xy(xy), ControllerSetting::X(value)) => {
            xy.x = in_range("x", value, LINK_VALUE_RANGE)?;
        }
        (ControllerKind::Xy(xy), ControllerSetting::Y(value)) => {
            xy.y = in_range("y", value, LINK_VALUE_RANGE)?;
        }
        (_, setting) => return Err(wrong(&setting)),
    }
    if let ControllerKind::Keyboard(keyboard) = &next
        && keyboard.key_low >= keyboard.key_high
    {
        return Err(Invalid::KeyRange {
            low: keyboard.key_low,
            high: keyboard.key_high,
        }
        .into());
    }
    Ok(next)
}

pub(super) fn set_internal(
    project: &Project,
    id: ControllerId,
    setting: ControllerSetting,
) -> Result<Built, ControlError> {
    let current = controller(project, id)?;
    let field = match setting {
        ControllerSetting::Name(name) => ControllerField::Name(name.trim().to_owned()),
        ControllerSetting::Lfo(spec) => {
            if current.kind.lfo().is_none() {
                return Err(Invalid::ControllerSetting {
                    setting: "lfo",
                    kind: kind_name(current.kind.tag()),
                }
                .into());
            }
            ControllerField::Lfo(lfo_from(spec)?)
        }
        setting => ControllerField::Kind(changed_kind(project, &current.kind, setting)?),
    };
    Ok(Built::done(vec![Edit::SetController { id, field }]))
}

fn full_link(target: AutomationTargetSpec) -> ControllerLinkSpec {
    ControllerLinkSpec {
        target,
        output: 0,
        min: None,
        max: None,
        curve: None,
    }
}

pub(super) fn link(
    project: &Project,
    id: ControllerId,
    target: AutomationTargetSpec,
) -> Result<Built, ControlError> {
    let current = controller(project, id)?;
    let target_key = AutomationTarget::from(target);
    if current.targets.iter().any(|link| link.target == target_key) {
        check_target(project, target_key)?;
        return Ok(Built::done(Vec::new()));
    }
    link_internal(project, id, full_link(target))
}

pub(super) fn link_internal(
    project: &Project,
    id: ControllerId,
    spec: ControllerLinkSpec,
) -> Result<Built, ControlError> {
    let current = controller(project, id)?;
    let link = link_from(project, current.kind.tag(), spec)?;
    let mut targets = current.targets.clone();
    match targets.iter_mut().find(|other| other.target == link.target) {
        Some(existing) if *existing == link => return Ok(Built::done(Vec::new())),
        Some(existing) => *existing = link,
        None => targets.push(link),
    }
    Ok(targets_field(id, targets))
}

pub(super) fn unlink(
    project: &Project,
    id: ControllerId,
    target: AutomationTargetSpec,
) -> Result<Built, ControlError> {
    let target = AutomationTarget::from(target);
    let mut targets = controller(project, id)?.targets.clone();
    let before = targets.len();
    targets.retain(|linked| linked.target != target);
    if targets.len() == before {
        return Ok(Built::done(Vec::new()));
    }
    Ok(targets_field(id, targets))
}

pub(super) fn delete(project: &Project, id: ControllerId) -> Result<Built, ControlError> {
    controller(project, id)?;
    Ok(Built::done(vec![Edit::RemoveController { id }]))
}
