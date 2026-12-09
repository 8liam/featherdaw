use crate::{ParamCurve, ParamDescriptor, ParamId, ParamKind, ParamUnit};

#[derive(Clone, Copy)]
pub(in crate::builtin) enum Scale {
    Linear(ParamUnit),
    Log(ParamUnit),
    Steps(ParamUnit),
    Choice(&'static [&'static str]),
    Toggle,
}

/// The same specifications drive the editor and incoming parameter events.
#[derive(Clone, Copy)]
pub(in crate::builtin) struct Param(pub &'static str, pub f64, pub f64, pub f64, pub Scale);

impl Param {
    fn descriptor(self, id: u32) -> ParamDescriptor {
        let Self(name, min, max, default, scale) = self;
        let kind = match scale {
            Scale::Linear(unit) => ParamKind::Continuous {
                unit,
                curve: ParamCurve::Linear,
            },
            Scale::Log(unit) => ParamKind::Continuous {
                unit,
                curve: ParamCurve::Logarithmic,
            },
            Scale::Steps(unit) => ParamKind::Stepped { unit },
            Scale::Choice(labels) => {
                return ParamDescriptor::choice(id, name, labels, default as usize);
            }
            Scale::Toggle => ParamKind::Toggle,
        };
        ParamDescriptor {
            id: ParamId(id),
            name: name.into(),
            min,
            max,
            default,
            kind,
        }
    }

    fn clamp(self, value: f64) -> f64 {
        let Self(_, min, max, default, scale) = self;
        let value = if value.is_nan() {
            default
        } else {
            value.clamp(min, max)
        };
        match scale {
            Scale::Linear(_) | Scale::Log(_) => value,
            _ => value.round(),
        }
    }
}

pub(in crate::builtin) fn descriptors(specs: &[Param]) -> Vec<ParamDescriptor> {
    specs
        .iter()
        .enumerate()
        .map(|(id, param)| param.descriptor(id as u32))
        .collect()
}

pub(in crate::builtin) fn defaults<const N: usize>(specs: &[Param; N]) -> [f64; N] {
    specs.map(|param| param.3)
}

pub(in crate::builtin) fn set<const N: usize>(
    specs: &[Param; N],
    values: &mut [f64; N],
    id: ParamId,
    value: f64,
) {
    if let Some(slot) = values.get_mut(id.0 as usize) {
        *slot = specs[id.0 as usize].clamp(value);
    }
}
