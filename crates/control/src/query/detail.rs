//! Detailed views of one pattern, mixer track or automation envelope.

use studio_core::{
    AutomationId, EditError, ExpressionKind, MixerTrackIndex, Note, PatternId, Project,
};

use super::snapshot::effect_summary;
use crate::error::ControlError;
use crate::view::*;

pub(super) fn pattern(project: &Project, id: PatternId) -> Result<PatternDetail, ControlError> {
    let pattern = project.pattern(id).ok_or(EditError::PatternNotFound(id))?;
    Ok(PatternDetail {
        id,
        name: pattern.name.clone(),
        length: pattern.length_ticks(project.time_signature),
        lanes: pattern
            .lanes
            .iter()
            .map(|lane| LaneDetail {
                channel: lane.channel,
                notes: lane
                    .notes
                    .iter()
                    .map(|note| NoteView {
                        id: note.id,
                        start: note.start,
                        length: note.length,
                        key: note.key,
                        velocity: note.velocity,
                        pan: note.pan,
                        muted: note.muted,
                        release: note.expr.release,
                        mod_x: note.expr.mod_x,
                        mod_y: note.expr.mod_y,
                        glide: note.expr.glide.into(),
                        color: note.expr.color.0,
                        fine_pitch: note.expr.fine_pitch,
                        group: note.expr.group,
                        accent: note.expr.accent,
                        bend: curve(note, ExpressionKind::Bend),
                        pressure: curve(note, ExpressionKind::Pressure),
                        timbre: curve(note, ExpressionKind::Timbre),
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// One curve of `note` as (ticks after the start, value) points.
fn curve(note: &Note, kind: ExpressionKind) -> Vec<(u64, f32)> {
    note.expr.curves.as_ref().map_or_else(Vec::new, |curves| {
        curves
            .points(kind)
            .iter()
            .map(|point| (point.at.0, point.value))
            .collect()
    })
}

pub(super) fn mixer_track(
    project: &Project,
    index: MixerTrackIndex,
) -> Result<MixerTrackDetail, ControlError> {
    let track = project
        .mixer_track(index)
        .ok_or(EditError::MixerTrackOutOfRange(index))?;
    Ok(MixerTrackDetail {
        index,
        name: track.name.clone(),
        volume: track.volume,
        pan: track.pan,
        muted: track.muted,
        solo: track.solo,
        route_to: track.route_to,
        tools: MixerTrackTools::from(track),
        channels: project
            .channels
            .iter()
            .filter(|channel| channel.mixer_track == index)
            .map(|channel| channel.id)
            .collect(),
        effects: track
            .effects
            .iter()
            .map(|slot| EffectDetail {
                slot: effect_summary(slot),
                params: slot
                    .processor
                    .state
                    .params
                    .iter()
                    .map(|param| (param.id.0, param.value))
                    .collect(),
            })
            .collect(),
        sends: track
            .sends
            .iter()
            .map(|send| (send.to, send.level))
            .collect(),
        sidechain_sends: track
            .sends
            .iter()
            .filter(|send| send.sidechain)
            .map(|send| send.to)
            .collect(),
    })
}

pub(super) fn automation(
    project: &Project,
    id: AutomationId,
) -> Result<AutomationDetail, ControlError> {
    let envelope = project
        .automation(id)
        .ok_or(EditError::AutomationNotFound(id))?;
    Ok(AutomationDetail {
        id,
        name: envelope.name.clone(),
        target: envelope.target.into(),
        points: envelope
            .points
            .iter()
            .map(|point| PointView {
                time: point.time,
                value: point.value,
                curve: point.shape.into(),
                tension: point.tension,
            })
            .collect(),
    })
}

/// Whether the item an automation or controller target names still exists.
/// Whether a controller link's target is still in the project.
pub(super) fn link_target_exists(project: &Project, target: studio_core::LinkTarget) -> bool {
    use studio_core::{LinkAction, LinkTarget};
    match target {
        LinkTarget::Value(target) => target_exists(project, target),
        LinkTarget::Action(LinkAction::MixerSend { track, to }) => {
            project.mixer_track(track).is_some() && project.mixer_track(to).is_some()
        }
        LinkTarget::Action(LinkAction::Transport(_)) => true,
    }
}

pub(super) fn target_exists(project: &Project, target: studio_core::AutomationTarget) -> bool {
    use studio_core::AutomationTarget;
    match target {
        AutomationTarget::Channel { channel, .. } => project.channel(channel).is_some(),
        AutomationTarget::MixerTrack { track, .. } => project.mixer_track(track).is_some(),
        AutomationTarget::SendLevel { track, to } => project
            .mixer_track(track)
            .is_some_and(|strip| strip.sends.iter().any(|send| send.to == to)),
        AutomationTarget::EffectSlot { slot, .. } => project.effect(slot).is_some(),
        AutomationTarget::Processor { owner, .. } => project.processor(owner).is_some(),
        AutomationTarget::Tempo => true,
    }
}
