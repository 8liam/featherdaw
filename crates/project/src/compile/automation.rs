//! Turns automation envelopes and their clips into engine lanes.

use std::collections::HashMap;
use std::sync::Arc;

use studio_core::{
    AutomationId, AutomationScale, AutomationTarget, CHANNEL_PITCH_RANGE, CHANNEL_VOLUME_MAX,
    ChannelAutomation, ChannelId, ClipSource, MAX_AUTOMATION_LANES, MAX_PEAK_CONTROLLERS,
    MixerAutomation, Project, RenderAutomation, RenderAutomationSpan, RenderAutomationTarget,
    RenderControllerTarget, RenderPeakController, TEMPO_AUTOMATION_MAX, TEMPO_AUTOMATION_MIN,
};
use studio_plugin::ParamDescriptor;

use crate::config::MIXER_VOLUME_MAX;
use crate::processors::ProcessorSlots;

/// How envelope values map to a target's plain value. Processor targets
/// need the parameter's descriptor; other targets have fixed ranges.
pub fn automation_scale(
    target: AutomationTarget,
    param: Option<&ParamDescriptor>,
) -> Option<AutomationScale> {
    let linear = |min: f64, max: f64| Some(AutomationScale::Linear { min, max });
    match target {
        AutomationTarget::Channel { param, .. } => match param {
            ChannelAutomation::Volume => linear(0.0, f64::from(CHANNEL_VOLUME_MAX)),
            ChannelAutomation::Pan => linear(-1.0, 1.0),
            ChannelAutomation::Pitch => linear(-CHANNEL_PITCH_RANGE, CHANNEL_PITCH_RANGE),
        },
        AutomationTarget::MixerTrack { param, .. } => match param {
            MixerAutomation::Volume => linear(0.0, f64::from(MIXER_VOLUME_MAX)),
            MixerAutomation::Pan => linear(-1.0, 1.0),
        },
        AutomationTarget::Processor { .. } => param.cloned().map(AutomationScale::Param),
        AutomationTarget::Tempo => linear(TEMPO_AUTOMATION_MIN, TEMPO_AUTOMATION_MAX),
    }
}

/// The engine target of an automation target, if it still exists.
fn resolve(
    project: &Project,
    target: AutomationTarget,
    channels: &HashMap<ChannelId, u32>,
    slots: &ProcessorSlots,
) -> Option<(RenderAutomationTarget, AutomationScale)> {
    let engine = match target {
        AutomationTarget::Channel { channel, param } => {
            let index = *channels.get(&channel)?;
            match param {
                ChannelAutomation::Volume => RenderAutomationTarget::ChannelVolume(index),
                ChannelAutomation::Pan => RenderAutomationTarget::ChannelPan(index),
                ChannelAutomation::Pitch => RenderAutomationTarget::ChannelPitch(index),
            }
        }
        AutomationTarget::MixerTrack { track, param } => {
            project.mixer_track(track)?;
            match param {
                MixerAutomation::Volume => RenderAutomationTarget::MixerVolume(track.0),
                MixerAutomation::Pan => RenderAutomationTarget::MixerPan(track.0),
            }
        }
        AutomationTarget::Processor { owner, param } => RenderAutomationTarget::Processor {
            slot: slots.get(owner)?,
            param,
        },
        AutomationTarget::Tempo => RenderAutomationTarget::Tempo,
    };
    let param = match target {
        AutomationTarget::Processor { owner, param } => slots.param(owner, param),
        _ => None,
    };
    Some((engine, automation_scale(target, param)?))
}

/// The peak controllers with their targets resolved to engine targets.
/// Targets that no longer exist are skipped, as for automation.
pub(super) fn compile_controllers(
    project: &Project,
    channels: &HashMap<ChannelId, u32>,
    slots: &ProcessorSlots,
) -> Vec<RenderPeakController> {
    project
        .controllers
        .iter()
        .take(MAX_PEAK_CONTROLLERS)
        .map(|controller| RenderPeakController {
            source: controller.source.0,
            base: controller.base,
            volume: controller.volume,
            tension: controller.tension,
            attack_ms: controller.attack_ms,
            release_ms: controller.release_ms,
            targets: controller
                .targets
                .iter()
                .filter_map(|target| resolve(project, *target, channels, slots))
                .map(|(target, scale)| RenderControllerTarget { target, scale })
                .collect(),
        })
        .collect()
}

/// One lane per target that has audible automation clips. Clips of the same
/// target are cut where the next one starts, so the later clip wins.
pub(super) fn compile_automation(
    project: &Project,
    channels: &HashMap<ChannelId, u32>,
    audible: impl Fn(&studio_core::Clip) -> bool,
    slots: &ProcessorSlots,
) -> Vec<RenderAutomation> {
    let envelopes: HashMap<AutomationId, _> = project
        .automation
        .iter()
        .filter(|automation| !automation.points.is_empty())
        .map(|automation| {
            let points: Arc<[_]> = Arc::from(automation.points.as_slice());
            (automation.id, (automation.target, points))
        })
        .collect();
    let mut lanes: Vec<RenderAutomation> = Vec::new();
    let mut clips: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| audible(clip))
        .filter_map(|clip| {
            let ClipSource::Automation { automation, offset } = clip.source else {
                return None;
            };
            let (target, points) = envelopes.get(&automation)?;
            Some((*target, clip, offset, Arc::clone(points)))
        })
        .collect();
    clips.sort_by_key(|(_, clip, _, _)| (clip.start, clip.id));
    for (target, clip, offset, points) in clips {
        let Some((engine, scale)) = resolve(project, target, channels, slots) else {
            continue;
        };
        let span = RenderAutomationSpan {
            start: clip.start,
            end: clip.start.saturating_add(clip.length),
            offset,
            points,
        };
        if let Some(lane) = lanes.iter_mut().find(|lane| lane.target == engine) {
            if let Some(last) = lane.spans.last_mut()
                && last.end > span.start
            {
                last.end = span.start;
            }
            lane.spans.retain(|span| span.end > span.start);
            lane.spans.push(span);
        } else if lanes.len() < MAX_AUTOMATION_LANES {
            lanes.push(RenderAutomation {
                target: engine,
                scale,
                spans: vec![span],
            });
        } else {
            tracing::warn!("too many automated targets; the rest are skipped");
        }
    }
    for lane in &mut lanes {
        lane.spans.retain(|span| span.end > span.start);
    }
    lanes.retain(|lane| !lane.spans.is_empty());
    lanes
}
