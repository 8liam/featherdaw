//! FL automation targets and values in FeatherDAW terms.

use studio_core::{
    ChannelAutomation, CurveShape, EFFECT_SWITCH_ON, MixerAutomation, SlotAutomation,
};

use super::config::*;
use super::parse::mixer_place;

/// What an FL automation drives, still by FL's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlTarget {
    Channel {
        channel: u16,
        param: ChannelAutomation,
    },
    Mixer {
        insert: u16,
        param: MixerAutomation,
    },
    /// The level of the route from one insert to another.
    Send {
        insert: u16,
        to: u16,
    },
    /// The on state or mix of a mixer effect slot.
    Slot {
        insert: u16,
        slot: u16,
        param: SlotAutomation,
    },
    Tempo,
    /// A parameter of a channel's plugin or a mixer slot's effect, by FL's
    /// parameter number.
    Plugin {
        owner: FlPluginOwner,
        index: u16,
    },
    /// Something FeatherDAW cannot automate, named for the warning.
    Unsupported(&'static str),
}

/// What holds an automated plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlPluginOwner {
    /// A channel's generator, by FL channel number.
    Channel(u16),
    /// An effect, by FL insert and slot.
    Slot { insert: u16, slot: u16 },
}

/// The target of an automation link's target word.
pub(crate) fn target(word: u32) -> FlTarget {
    if word == TARGET_TEMPO {
        return FlTarget::Tempo;
    }
    let place = u16::try_from(word >> TARGET_PLACE_SHIFT).unwrap_or(u16::MAX);
    let setting = u16::try_from(word & TARGET_SETTING_BITS).unwrap_or(0);
    let index = setting & TARGET_PLUGIN_INDEX_BITS;
    if word < TARGET_CHANNEL_LIMIT {
        if setting & TARGET_PLUGIN_PARAM != 0 {
            return FlTarget::Plugin {
                owner: FlPluginOwner::Channel(place),
                index,
            };
        }
        return match control_param(setting) {
            Some(param) => FlTarget::Channel {
                channel: place,
                param,
            },
            None => FlTarget::Unsupported("channel settings other than volume, pan and pitch"),
        };
    }
    if setting & TARGET_PLUGIN_PARAM != 0 {
        if place < MIXER_PLACE_BASE {
            return FlTarget::Unsupported("parameters of plugins outside the mixer and channels");
        }
        let (insert, slot) = mixer_place(place);
        return FlTarget::Plugin {
            owner: FlPluginOwner::Slot { insert, slot },
            index,
        };
    }
    if setting & TARGET_MIXER_MARK_MASK == TARGET_MIXER_MARK {
        let (insert, slot) = mixer_place(place);
        let slot_target = |param| FlTarget::Slot {
            insert,
            slot,
            param,
        };
        return match u8::try_from(setting & TARGET_SETTING_MASK).unwrap_or(0) {
            PARAM_VOLUME => FlTarget::Mixer {
                insert,
                param: MixerAutomation::Volume,
            },
            PARAM_PAN => FlTarget::Mixer {
                insert,
                param: MixerAutomation::Pan,
            },
            id @ PARAM_ROUTE_FIRST..=PARAM_ROUTE_LAST => FlTarget::Send {
                insert,
                to: u16::from(id - PARAM_ROUTE_FIRST),
            },
            PARAM_SLOT_ENABLED => slot_target(SlotAutomation::Enabled),
            PARAM_SLOT_MIX => slot_target(SlotAutomation::Mix),
            _ => FlTarget::Unsupported("mixer settings other than volume and pan"),
        };
    }
    FlTarget::Unsupported("song settings other than tempo")
}

/// The channel setting of a pattern control point or channel target.
pub(crate) fn control_param(setting: u16) -> Option<ChannelAutomation> {
    match setting {
        TARGET_CHANNEL_VOLUME => Some(ChannelAutomation::Volume),
        TARGET_CHANNEL_PAN => Some(ChannelAutomation::Pan),
        TARGET_CHANNEL_PITCH => Some(ChannelAutomation::Pitch),
        _ => None,
    }
}

/// A channel setting's FeatherDAW value from FL's own unit: volume and pan
/// 0 to 12800, pitch in cents.
pub(crate) fn channel_plain(param: ChannelAutomation, raw: f64) -> f64 {
    match param {
        ChannelAutomation::Volume => raw / f64::from(CHANNEL_VOLUME_UNITY),
        ChannelAutomation::Pan => {
            let centre = f64::from(CHANNEL_PAN_CENTRE);
            (raw - centre) / centre
        }
        ChannelAutomation::Pitch => raw / CENTS_PER_SEMITONE,
    }
}

/// The FeatherDAW value of an automation clip's level (0 to 1 over the
/// target's FL range).
pub(crate) fn clip_plain(target: FlTarget, level: f64) -> Option<f64> {
    let level = level.clamp(0.0, 1.0);
    Some(match target {
        FlTarget::Channel { param, .. } => {
            let raw = match param {
                ChannelAutomation::Volume | ChannelAutomation::Pan => level * CHANNEL_LEVEL_FULL,
                ChannelAutomation::Pitch => (level * 2.0 - 1.0) * CHANNEL_PITCH_CENTS,
            };
            channel_plain(param, raw)
        }
        FlTarget::Mixer { param, .. } => match param {
            MixerAutomation::Volume => f64::from(super::convert::mixer_gain(
                (level * MIXER_VOLUME_FULL) as i32,
            )),
            MixerAutomation::Pan => level * 2.0 - 1.0,
        },
        // Both span 0 to FL's full level, which imports as unity.
        FlTarget::Send { .. }
        | FlTarget::Slot {
            param: SlotAutomation::Mix,
            ..
        } => level,
        FlTarget::Slot {
            param: SlotAutomation::Enabled,
            ..
        } => f64::from(u8::from(level >= EFFECT_SWITCH_ON)),
        FlTarget::Tempo => {
            (TEMPO_MILLI_MIN + level * (TEMPO_MILLI_MAX - TEMPO_MILLI_MIN)) / MILLI_PER_UNIT
        }
        FlTarget::Plugin { .. } | FlTarget::Unsupported(_) => return None,
    })
}

/// The FeatherDAW curve of an FL automation point's mode.
pub(crate) fn shape(mode: u8) -> CurveShape {
    match mode {
        CURVE_HOLD => CurveShape::Hold,
        CURVE_STAIRS => CurveShape::Stairs,
        CURVE_SMOOTH => CurveShape::Smooth,
        CURVE_PULSE => CurveShape::Pulse,
        mode if CURVE_DOUBLE.contains(&mode) => CurveShape::DoubleCurve,
        _ => CurveShape::Single,
    }
}
