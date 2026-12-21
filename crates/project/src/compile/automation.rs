//! Turns automation envelopes and their clips into engine lanes.

use std::collections::HashMap;
use std::sync::Arc;

use studio_core::{
    AutomationId, AutomationScale, AutomationTarget, CHANNEL_PITCH_RANGE, CHANNEL_VOLUME_MAX,
    ChannelAutomation, ChannelId, ClipSource, ControllerKind, Lfo, MAX_AUTOMATION_LANES,
    MAX_PEAK_CONTROLLER_TARGETS, MAX_PEAK_CONTROLLERS, MIXER_SEND_LEVEL_MAX, MixerAutomation,
    Project, RenderAutomation, RenderAutomationSpan, RenderAutomationTarget, RenderController,
    RenderControllerKind, RenderControllerTarget, SlotAutomation, TEMPO_AUTOMATION_MAX,
    TEMPO_AUTOMATION_MIN, parse_formula,
};
use studio_plugin::ParamDescriptor;

use super::compile::effect_position;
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
        AutomationTarget::SendLevel { .. } => linear(0.0, f64::from(MIXER_SEND_LEVEL_MAX)),
        AutomationTarget::EffectSlot { .. } => linear(0.0, 1.0),
        AutomationTarget::Processor { .. } => param.cloned().map(AutomationScale::Param),
        AutomationTarget::Tempo => linear(TEMPO_AUTOMATION_MIN, TEMPO_AUTOMATION_MAX),
    }
}

/// The knob position, 0 to 1, the song's automation gives `target` at
/// song position `tick`, as the engine plays it: the latest audible clip
/// that starts at or before `tick` wins, and holds its last value after it
/// ends. `None` before the first clip, or when no clip automates `target`.
pub fn automation_position(project: &Project, target: AutomationTarget, tick: f64) -> Option<f64> {
    let tracks = super::compile::audible_tracks(project);
    let (clip, automation, offset) = project
        .playlist
        .clips
        .iter()
        .filter(|clip| !clip.muted && clip.length.0 > 0 && tracks.contains(&clip.track))
        .filter(|clip| clip.start.0 as f64 <= tick)
        .filter_map(|clip| {
            let ClipSource::Automation { automation, offset } = clip.source else {
                return None;
            };
            let automation = project
                .automation
                .iter()
                .find(|lane| lane.id == automation && lane.target == target)?;
            Some((clip, automation, offset))
        })
        .max_by_key(|(clip, _, _)| (clip.start, clip.id))?;
    let end = clip.start.saturating_add(clip.length).0 as f64;
    let inner = tick.min(end) - clip.start.0 as f64 + offset.0 as f64;
    studio_core::value_at(&automation.points, inner).map(f64::from)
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
        AutomationTarget::SendLevel { track, to } => {
            project
                .mixer_track(track)?
                .sends
                .iter()
                .find(|send| send.to == to)?;
            RenderAutomationTarget::MixerSend {
                track: track.0,
                to: to.0,
            }
        }
        AutomationTarget::EffectSlot { slot, param } => {
            let (track, index) = effect_position(project, slot, slots)?;
            match param {
                SlotAutomation::Mix => RenderAutomationTarget::EffectMix { track, index },
                SlotAutomation::Enabled => RenderAutomationTarget::EffectEnabled { track, index },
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

/// The engine form of a controller kind, with channels resolved to
/// indices. A formula that no longer parses outputs 0.0.
fn render_kind(kind: &ControllerKind, channels: &HashMap<ChannelId, u32>) -> RenderControllerKind {
    match kind {
        ControllerKind::Peak(peak) => RenderControllerKind::Peak {
            source: peak.source.0,
            base: peak.base,
            volume: peak.volume,
            tension: peak.tension,
            attack_ms: peak.attack_ms,
            release_ms: peak.release_ms,
        },
        ControllerKind::Envelope(envelope) => RenderControllerKind::Envelope {
            channel: channels.get(&envelope.channel).copied(),
            points: Arc::from(envelope.points.as_slice()),
            sustain: envelope.sustain.map(usize::from),
        },
        ControllerKind::Keyboard(keyboard) => RenderControllerKind::Keyboard {
            channel: channels.get(&keyboard.channel).copied(),
            key_low: keyboard.key_low,
            key_high: keyboard.key_high,
        },
        ControllerKind::Formula(formula) => RenderControllerKind::Formula {
            ops: parse_formula(&formula.expression)
                .map(|parsed| parsed.ops().to_vec())
                .unwrap_or_default(),
            inputs: [formula.a, formula.b, formula.c],
        },
        ControllerKind::Xy(xy) => RenderControllerKind::Xy { x: xy.x, y: xy.y },
    }
}

/// The internal controllers with their targets resolved to engine targets.
/// Targets that no longer exist are skipped, as for automation.
pub(super) fn compile_controllers(
    project: &Project,
    channels: &HashMap<ChannelId, u32>,
    slots: &ProcessorSlots,
) -> Vec<RenderController> {
    project
        .controllers
        .iter()
        .take(MAX_PEAK_CONTROLLERS)
        .map(|controller| RenderController {
            kind: render_kind(&controller.kind, channels),
            lfo: controller.kind.lfo().copied().unwrap_or(Lfo {
                amount: 0.0,
                ..Lfo::default()
            }),
            targets: controller
                .targets
                .iter()
                .take(MAX_PEAK_CONTROLLER_TARGETS)
                .filter_map(|link| {
                    let (target, scale) = resolve(project, link.target, channels, slots)?;
                    Some(RenderControllerTarget {
                        output: link.output,
                        target,
                        scale,
                        min: link.min,
                        max: link.max,
                        curve: link.curve,
                    })
                })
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
