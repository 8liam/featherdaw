//! VST3 parameters as plain values.
//!
//! VST3 values are normalized 0 to 1. Continuous parameters use the
//! normalized value as their plain value; stepped ones use whole steps from
//! 0 to the step count, so knobs snap and projects store readable numbers.

use std::borrow::Cow;

use studio_plugin::{ParamCurve, ParamDescriptor, ParamId, ParamKind, ParamUnit};

use crate::config::{FLAG_HIDDEN, FLAG_LIST, FLAG_READ_ONLY, MAX_CHOICES};

/// What the plugin reports about a parameter.
pub(crate) struct Vst3Param {
    pub(crate) id: u32,
    pub(crate) title: String,
    pub(crate) step_count: i32,
    pub(crate) default_normalized: f64,
    pub(crate) flags: i32,
}

/// Plain value to normalized.
pub(crate) fn to_normalized(step_count: i32, plain: f64) -> f64 {
    if step_count > 0 {
        (plain / f64::from(step_count)).clamp(0.0, 1.0)
    } else {
        plain.clamp(0.0, 1.0)
    }
}

/// Normalized value to plain.
pub(crate) fn to_plain(step_count: i32, normalized: f64) -> f64 {
    if step_count > 0 {
        (normalized * f64::from(step_count)).round()
    } else {
        normalized
    }
}

/// Whether the parameter is shown and saved.
pub(crate) fn visible(param: &Vst3Param) -> bool {
    param.flags & (FLAG_READ_ONLY | FLAG_HIDDEN) == 0
}

/// The descriptor of a visible parameter. `label` names a step.
pub(crate) fn descriptor(param: &Vst3Param, label: impl Fn(f64) -> String) -> ParamDescriptor {
    let steps = param.step_count;
    let kind = match steps {
        0 => ParamKind::Continuous {
            unit: ParamUnit::None,
            curve: ParamCurve::Linear,
        },
        1 => ParamKind::Toggle,
        _ if param.flags & FLAG_LIST != 0 && steps < MAX_CHOICES => ParamKind::Choice {
            labels: (0..=steps)
                .map(|step| Cow::Owned(label(to_normalized(steps, f64::from(step)))))
                .collect(),
        },
        _ => ParamKind::Stepped {
            unit: ParamUnit::None,
        },
    };
    ParamDescriptor {
        id: ParamId(param.id),
        name: Cow::Owned(param.title.clone()),
        min: 0.0,
        max: f64::from(steps.max(1)),
        default: to_plain(steps, param.default_normalized),
        kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepped_values_round_trip() {
        assert_eq!(to_plain(4, to_normalized(4, 3.0)), 3.0);
        assert_eq!(to_normalized(0, 0.25), 0.25);
        let param = Vst3Param {
            id: 7,
            title: "Mode".into(),
            step_count: 2,
            default_normalized: 0.5,
            flags: FLAG_LIST,
        };
        let descriptor = descriptor(&param, |n| format!("{n}"));
        assert_eq!(descriptor.default, 1.0);
        assert!(matches!(descriptor.kind, ParamKind::Choice { ref labels } if labels.len() == 3));
    }
}
