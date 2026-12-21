//! FL automation targets and values in FeatherDAW terms.

use studio_core::{ChannelAutomation, CurveShape, MixerAutomation};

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
    Tempo,
    /// Something FeatherDAW cannot automate, named for the warning.
    Unsupported(&'static str),
}

/// The target of an automation link's target word.
pub(crate) fn target(word: u32) -> FlTarget {
    if word == TARGET_TEMPO {
        return FlTarget::Tempo;
    }
    let place = u16::try_from(word >> TARGET_PLACE_SHIFT).unwrap_or(u16::MAX);
    let setting = u16::try_from(word & TARGET_SETTING_BITS).unwrap_or(0);
    if word < TARGET_CHANNEL_LIMIT {
        if setting & TARGET_PLUGIN_PARAM != 0 {
            return FlTarget::Unsupported("plugin parameters");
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
        return FlTarget::Unsupported("plugin parameters");
    }
    if setting & TARGET_MIXER_MARK_MASK == TARGET_MIXER_MARK {
        let (insert, _) = mixer_place(place);
        let param = match u8::try_from(setting & TARGET_SETTING_MASK).unwrap_or(0) {
            PARAM_VOLUME => Some(MixerAutomation::Volume),
            PARAM_PAN => Some(MixerAutomation::Pan),
            _ => None,
        };
        return match param {
            Some(param) => FlTarget::Mixer { insert, param },
            None => FlTarget::Unsupported("mixer settings other than volume and pan"),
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
        FlTarget::Tempo => {
            (TEMPO_MILLI_MIN + level * (TEMPO_MILLI_MAX - TEMPO_MILLI_MIN)) / MILLI_PER_UNIT
        }
        FlTarget::Unsupported(_) => return None,
    })
}

/// The FeatherDAW curve of an FL automation point's mode.
pub(crate) fn shape(mode: u8) -> CurveShape {
    match mode {
        CURVE_HOLD => CurveShape::Hold,
        CURVE_STAIRS => CurveShape::Stairs,
        CURVE_SMOOTH => CurveShape::Smooth,
        _ => CurveShape::Single,
    }
}
