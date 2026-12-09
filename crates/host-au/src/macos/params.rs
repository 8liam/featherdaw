//! Audio Unit parameter info to parameter descriptors.

use std::borrow::Cow;

use studio_plugin::{ParamCurve, ParamDescriptor, ParamId, ParamKind, ParamUnit};

use super::config::{
    FLAG_LOGARITHMIC, FLAG_READABLE, FLAG_WRITABLE, UNIT_BOOLEAN, UNIT_DECIBELS, UNIT_HERTZ,
    UNIT_INDEXED, UNIT_MILLISECONDS, UNIT_SEMITONES,
};
use super::ffi::Unit;

/// Every writable global parameter of `unit`.
pub(crate) fn descriptors(unit: &Unit) -> Vec<ParamDescriptor> {
    unit.parameter_ids()
        .into_iter()
        .filter_map(|id| {
            let info = unit.parameter_info(id)?;
            if info.flags & FLAG_READABLE != 0 && info.flags & FLAG_WRITABLE == 0 {
                return None;
            }
            let (min, max) = (f64::from(info.min), f64::from(info.max));
            let max = if max > min { max } else { min + 1.0 };
            let unit_of = |unit: u32| match unit {
                UNIT_HERTZ => ParamUnit::Hertz,
                UNIT_DECIBELS => ParamUnit::Decibels,
                UNIT_MILLISECONDS => ParamUnit::Milliseconds,
                UNIT_SEMITONES => ParamUnit::Semitones,
                _ => ParamUnit::None,
            };
            let kind = match info.unit {
                UNIT_BOOLEAN => ParamKind::Toggle,
                UNIT_INDEXED => match unit.value_strings(id) {
                    Some(labels) if !labels.is_empty() => ParamKind::Choice {
                        labels: labels.into_iter().map(Cow::Owned).collect(),
                    },
                    _ => ParamKind::Stepped {
                        unit: ParamUnit::None,
                    },
                },
                other => ParamKind::Continuous {
                    unit: unit_of(other),
                    curve: if info.flags & FLAG_LOGARITHMIC != 0 && min > 0.0 {
                        ParamCurve::Logarithmic
                    } else {
                        ParamCurve::Linear
                    },
                },
            };
            let max = match &kind {
                ParamKind::Choice { labels } => min + labels.len().saturating_sub(1) as f64,
                _ => max,
            };
            Some(ParamDescriptor {
                id: ParamId(id),
                name: Cow::Owned(info.name),
                min,
                max,
                default: f64::from(info.default).clamp(min, max),
                kind,
            })
        })
        .collect()
}
