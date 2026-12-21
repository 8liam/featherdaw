//! Controller links: turning a MIDI message into a project edit.

use studio_core::{
    AutomationScale, AutomationTarget, Bpm, ChannelAutomation, ChannelField, ControlInput,
    ControllerLink, EFFECT_SWITCH_ON, Edit, EffectField, LinkAction, LinkTarget, MIDI_DATA_MAX,
    MIXER_SEND_LEVEL_MAX, MixerAutomation, MixerSend, MixerTrackField, Project, SlotAutomation,
};
use studio_plugin::ParamDescriptor;

use crate::automation_scale;

/// The knob position, 0.0 to 1.0, of a controller value 0 to 127.
pub fn controller_position(value: u8) -> f64 {
    f64::from(value.min(MIDI_DATA_MAX)) / f64::from(MIDI_DATA_MAX)
}

/// The links that a control change on `channel` with number `cc` drives.
pub fn links_for(
    project: &Project,
    channel: u8,
    cc: u8,
) -> impl Iterator<Item = &ControllerLink> + '_ {
    project
        .controller_links
        .iter()
        .filter(move |link| link.matches(channel, cc))
}

/// The links of the project that `input` drives.
pub fn links_hearing<'a>(
    project: &'a Project,
    input: &'a ControlInput,
) -> impl Iterator<Item = &'a ControllerLink> + 'a {
    project
        .controller_links
        .iter()
        .filter(move |link| link.hears(input))
}

/// How knob positions map to a link target's plain value. `param`
/// describes a processor parameter; other targets ignore it. `None` for
/// transport buttons and processor targets without a descriptor.
pub fn link_scale(target: LinkTarget, param: Option<&ParamDescriptor>) -> Option<AutomationScale> {
    match target {
        LinkTarget::Value(target) => automation_scale(target, param),
        LinkTarget::Action(LinkAction::MixerSend { .. }) => Some(AutomationScale::Linear {
            min: 0.0,
            max: f64::from(MIXER_SEND_LEVEL_MAX),
        }),
        LinkTarget::Action(LinkAction::Transport(_)) => None,
    }
}

/// The plain value `target` has now. `None` when it is gone, is a
/// transport button, or is not saved (channel pitch).
pub fn link_plain(
    project: &Project,
    target: LinkTarget,
    param: Option<&ParamDescriptor>,
) -> Option<f64> {
    let plain = match target {
        LinkTarget::Value(AutomationTarget::Channel { channel, param }) => {
            let channel = project.channel(channel)?;
            match param {
                ChannelAutomation::Volume => channel.volume,
                ChannelAutomation::Pan => channel.pan,
                ChannelAutomation::Pitch => return None,
            }
        }
        LinkTarget::Value(AutomationTarget::MixerTrack { track, param }) => {
            let strip = project.mixer_track(track)?;
            match param {
                MixerAutomation::Volume => strip.volume,
                MixerAutomation::Pan => strip.pan,
            }
        }
        LinkTarget::Value(AutomationTarget::Processor { owner, param: id }) => {
            let config = project.processor(owner)?;
            return config.state.param(id).or(param.map(|param| param.default));
        }
        LinkTarget::Value(AutomationTarget::Tempo) => return Some(project.tempo.0),
        LinkTarget::Value(AutomationTarget::EffectSlot { slot, param }) => {
            let effect = project.effect(slot)?;
            match param {
                SlotAutomation::Mix => effect.mix,
                SlotAutomation::Enabled => f32::from(u8::from(effect.enabled)),
            }
        }
        LinkTarget::Value(AutomationTarget::SendLevel { track, to })
        | LinkTarget::Action(LinkAction::MixerSend { track, to }) => project
            .mixer_track(track)?
            .sends
            .iter()
            .find(|send| send.to == to)
            .map_or(0.0, |send| send.level),
        LinkTarget::Action(LinkAction::Transport(_)) => return None,
    };
    Some(f64::from(plain))
}

/// The knob position, 0 to 1, `target` has now.
pub fn link_current(
    project: &Project,
    target: LinkTarget,
    param: Option<&ParamDescriptor>,
) -> Option<f64> {
    let scale = link_scale(target, param)?;
    Some(scale.to_normalized(link_plain(project, target, param)?))
}

/// The plain value a controller value gives `target`. `param` describes a
/// processor parameter; other targets ignore it. `None` when a processor
/// target has no descriptor.
pub fn controller_plain(
    target: AutomationTarget,
    value: u8,
    param: Option<&ParamDescriptor>,
) -> Option<f64> {
    let scale = automation_scale(target, param)?;
    Some(scale.to_plain(controller_position(value)))
}

/// The edit that sets `target` to the plain value of knob `position`, and
/// that plain value. `None` when the target is gone, is a transport
/// button, a processor target has no descriptor, or the target is not
/// saved in the project (channel pitch).
pub fn link_edit(
    project: &Project,
    target: LinkTarget,
    position: f64,
    param: Option<&ParamDescriptor>,
) -> Option<(Edit, f64)> {
    let plain = link_scale(target, param)?.to_plain(position.clamp(0.0, 1.0));
    let edit = match target {
        LinkTarget::Value(AutomationTarget::Channel { channel, param }) => {
            project.channel(channel)?;
            let field = match param {
                ChannelAutomation::Volume => ChannelField::Volume(plain as f32),
                ChannelAutomation::Pan => ChannelField::Pan(plain as f32),
                ChannelAutomation::Pitch => return None,
            };
            Edit::SetChannel { id: channel, field }
        }
        LinkTarget::Value(AutomationTarget::MixerTrack { track, param }) => {
            project.mixer_track(track)?;
            let field = match param {
                MixerAutomation::Volume => MixerTrackField::Volume(plain as f32),
                MixerAutomation::Pan => MixerTrackField::Pan(plain as f32),
            };
            Edit::SetMixerTrack {
                index: track,
                field,
            }
        }
        LinkTarget::Value(AutomationTarget::Processor { owner, param }) => {
            project.processor(owner)?;
            Edit::SetProcessorParam {
                target: owner,
                param,
                value: Some(plain),
            }
        }
        LinkTarget::Value(AutomationTarget::Tempo) => Edit::SetTempo {
            tempo: Bpm(plain).clamped(),
        },
        LinkTarget::Value(AutomationTarget::EffectSlot { slot, param }) => {
            project.effect(slot)?;
            let field = match param {
                SlotAutomation::Mix => EffectField::Mix(plain as f32),
                SlotAutomation::Enabled => EffectField::Enabled(plain >= EFFECT_SWITCH_ON),
            };
            Edit::SetEffect { id: slot, field }
        }
        LinkTarget::Value(AutomationTarget::SendLevel { track, to })
        | LinkTarget::Action(LinkAction::MixerSend { track, to }) => {
            let mut sends = project.mixer_track(track)?.sends.clone();
            let level = plain as f32;
            match sends.iter_mut().find(|send| send.to == to) {
                Some(send) => send.level = level,
                None => sends.push(MixerSend::audio(to, level)),
            }
            Edit::SetMixerSends {
                index: track,
                sends,
            }
        }
        LinkTarget::Action(LinkAction::Transport(_)) => return None,
    };
    Some((edit, plain))
}

/// The edit that sets `target` to where controller value `value` puts it.
/// `None` when the target is gone, a processor target has no descriptor, or
/// the target is not saved in the project (channel pitch).
pub fn controller_edit(
    project: &Project,
    target: AutomationTarget,
    value: u8,
    param: Option<&ParamDescriptor>,
) -> Option<Edit> {
    link_edit(
        project,
        LinkTarget::Value(target),
        controller_position(value),
        param,
    )
    .map(|(edit, _)| edit)
}

#[cfg(test)]
mod tests;
