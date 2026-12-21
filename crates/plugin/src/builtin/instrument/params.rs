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

/// The id of the parameter `name` in `specs`, found at compile time, so an
/// editor picture can read a value without spelling out its position.
/// Naming a parameter that does not exist fails the build.
pub(in crate::builtin) const fn param_id(specs: &[Param], name: &str) -> crate::ParamId {
    let mut index = 0;
    while index < specs.len() {
        if same(specs[index].0, name) {
            return crate::ParamId(index as u32);
        }
        index += 1;
    }
    // No parameter of that name: indexing an empty list fails the constant's
    // evaluation, so the build stops here.
    let none: [crate::ParamId; 0] = [];
    none[index]
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}
