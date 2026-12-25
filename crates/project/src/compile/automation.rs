//! Turns automation envelopes and their clips into engine lanes.

use std::collections::HashMap;
use std::sync::Arc;

use studio_core::{
    AutomationId, AutomationScale, AutomationTarget, CHANNEL_PITCH_RANGE, CHANNEL_VOLUME_MAX,
    ChannelAutomation, ChannelId, Clip, ClipSource, ControllerKind, Lfo, MAX_AUTOMATION_LANES,
    MAX_PEAK_CONTROLLER_TARGETS, MAX_PEAK_CONTROLLERS, MIXER_SEND_LEVEL_MAX, MixerAutomation,
    PatternId, Project, RenderAutomation, RenderAutomationSpan, RenderAutomationTarget,
    RenderController, RenderControllerKind, RenderControllerTarget, SlotAutomation,
    TEMPO_AUTOMATION_MAX, TEMPO_AUTOMATION_MIN, Tick, parse_formula,
};
use studio_plugin::ParamDescriptor;

use super::compile::effect_position;
use crate::config::{MAX_PATTERN_ENVELOPE_LOOPS, MIXER_VOLUME_MAX};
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

/// A target's own setting as a knob position, 0 to 1, as "init from
/// current value" starts an envelope. A processor target needs its
/// parameter's descriptor. `None` when the target is gone.
pub fn automation_current(
    project: &Project,
    target: AutomationTarget,
    param: Option<&ParamDescriptor>,
) -> Option<f32> {
    let plain = match target {
        AutomationTarget::Channel { channel, param } => {
            let channel = project.channel(channel)?;
            match param {
                ChannelAutomation::Volume => f64::from(channel.volume),
                ChannelAutomation::Pan => f64::from(channel.pan),
                ChannelAutomation::Pitch => 0.0,
            }
        }
        AutomationTarget::MixerTrack { track, param } => {
            let strip = project.mixer_track(track)?;
            match param {
                MixerAutomation::Volume => f64::from(strip.volume),
                MixerAutomation::Pan => f64::from(strip.pan),
            }
        }
        AutomationTarget::SendLevel { track, to } => {
            let strip = project.mixer_track(track)?;
            f64::from(strip.sends.iter().find(|send| send.to == to)?.level)
        }
        AutomationTarget::EffectSlot { slot, param } => {
            let effect = project.effect(slot)?;
            match param {
                SlotAutomation::Mix => f64::from(effect.mix),
                SlotAutomation::Enabled => f64::from(u8::from(effect.enabled)),
            }
        }
        AutomationTarget::Processor { owner, param: id } => {
            let descriptor = param?;
            let config = project.processor(owner)?;
            config.state.param(id).unwrap_or(descriptor.default)
        }
        AutomationTarget::Tempo => project.tempo.0,
    };
    let scale = automation_scale(target, param)?;
    Some(scale.to_normalized(plain) as f32)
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

/// The spans a pattern envelope plays under one pattern clip: one per loop
/// of the pattern inside the clip, each from the envelope start but the
/// first, which skips the clip's pattern offset.
fn pattern_spans(clip: &Clip, offset: Tick, loop_length: Tick) -> Vec<(Tick, Tick, Tick)> {
    let length = loop_length.0.max(1);
    let end = clip.start.saturating_add(clip.length);
    let mut spans = Vec::new();
    let (mut at, mut skip) = (clip.start, offset.0 % length);
    while at < end && spans.len() < MAX_PATTERN_ENVELOPE_LOOPS {
        let until = Tick(at.0.saturating_add(length - skip)).min(end);
        spans.push((at, until, Tick(skip)));
        (at, skip) = (until, 0);
    }
    spans
}

/// One lane per target that has audible automation clips or pattern
/// envelopes under audible pattern clips. Spans of the same target are cut
/// where the next one starts, so the later one wins.
pub(super) fn compile_automation(
    project: &Project,
    channels: &HashMap<ChannelId, u32>,
    audible: impl Fn(&studio_core::Clip) -> bool,
    slots: &ProcessorSlots,
) -> Vec<RenderAutomation> {
    // Every target is resolved once, however many clips drive it.
    let envelopes: HashMap<AutomationId, _> = project
        .automation
        .iter()
        .filter(|automation| !automation.points.is_empty())
        .filter_map(|automation| {
            let (target, scale) = resolve(project, automation.target, channels, slots)?;
            let points: Arc<[_]> = Arc::from(automation.points.as_slice());
            Some((automation.id, (target, scale, points)))
        })
        .collect();
    let mut by_pattern: HashMap<PatternId, Vec<AutomationId>> = HashMap::new();
    for automation in project.automation.iter().filter(|a| !a.points.is_empty()) {
        if let Some(pattern) = automation.pattern {
            by_pattern.entry(pattern).or_default().push(automation.id);
        }
    }
    let mut lanes: Vec<RenderAutomation> = Vec::new();
    let mut clips: Vec<_> = Vec::new();
    for clip in project.playlist.clips.iter().filter(|clip| audible(clip)) {
        match clip.source {
            ClipSource::Automation { automation, offset } => {
                if let Some(envelope) = envelopes.get(&automation) {
                    let end = clip.start.saturating_add(clip.length);
                    clips.push((envelope, clip.start, end, clip.id, offset));
                }
            }
            ClipSource::Pattern { pattern, offset } => {
                let (Some(owned), Some(found)) =
                    (by_pattern.get(&pattern), project.pattern(pattern))
                else {
                    continue;
                };
                let loop_length = found.length_ticks(project.time_signature);
                for (start, end, skip) in pattern_spans(clip, offset, loop_length) {
                    for automation in owned {
                        if let Some(envelope) = envelopes.get(automation) {
                            clips.push((envelope, start, end, clip.id, skip));
                        }
                    }
                }
            }
            ClipSource::Audio { .. } => {}
        }
    }
    clips.sort_by_key(|(_, start, _, id, _)| (*start, *id));
    for ((target, scale, points), start, end, _, offset) in clips {
        let span = RenderAutomationSpan {
            start,
            end,
            offset,
            points: Arc::clone(points),
        };
        if let Some(lane) = lanes.iter_mut().find(|lane| lane.target == *target) {
            // Only the last span can reach past this start or be empty: the
            // ones before it were cut when it was added.
            if let Some(last) = lane.spans.last_mut() {
                last.end = last.end.min(span.start);
                if last.end <= last.start {
                    lane.spans.pop();
                }
            }
            lane.spans.push(span);
        } else if lanes.len() < MAX_AUTOMATION_LANES {
            lanes.push(RenderAutomation {
                target: *target,
                scale: scale.clone(),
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
