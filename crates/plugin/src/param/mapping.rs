//! Range helpers and the knob mapping.

use super::types::{ParamCurve, ParamDescriptor, ParamKind, ParamUnit};

impl ParamDescriptor {
    /// A continuous parameter.
    pub fn continuous(
        id: u32,
        name: &'static str,
        range: (f64, f64),
        default: f64,
        unit: ParamUnit,
        curve: ParamCurve,
    ) -> Self {
        Self {
            id: super::ParamId(id),
            name: name.into(),
            min: range.0,
            max: range.1,
            default,
            kind: ParamKind::Continuous { unit, curve },
        }
    }

    /// A choice between named values, starting at zero.
    pub fn choice(id: u32, name: &'static str, labels: &[&'static str], default: usize) -> Self {
        Self {
            id: super::ParamId(id),
            name: name.into(),
            min: 0.0,
            max: labels.len().saturating_sub(1) as f64,
            default: default as f64,
            kind: ParamKind::Choice {
                labels: labels.iter().map(|label| (*label).into()).collect(),
            },
        }
    }

    /// Whether only whole values are valid.
    pub fn is_discrete(&self) -> bool {
        !matches!(self.kind, ParamKind::Continuous { .. })
    }

    /// `value` limited to the range, and rounded for discrete parameters.
    pub fn clamp(&self, value: f64) -> f64 {
        let (low, high) = (self.min.min(self.max), self.max.max(self.min));
        let value = if value.is_nan() { self.default } else { value };
        let value = value.clamp(low, high);
        if self.is_discrete() {
            value.round()
        } else {
            value
        }
    }

    fn logarithmic(&self) -> bool {
        matches!(
            self.kind,
            ParamKind::Continuous {
                curve: ParamCurve::Logarithmic,
                ..
            }
        ) && self.min > 0.0
            && self.max > self.min
    }

    /// Knob position, 0.0 to 1.0, of a value.
    pub fn to_normalized(&self, value: f64) -> f64 {
        let value = self.clamp(value);
        let span = self.max - self.min;
        if span <= 0.0 {
            return 0.0;
        }
        if self.logarithmic() {
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / span
        }
    }

    /// Value at a knob position, 0.0 to 1.0.
    pub fn from_normalized(&self, position: f64) -> f64 {
        let position = position.clamp(0.0, 1.0);
        let value = if self.logarithmic() {
            self.min * (self.max / self.min).powf(position)
        } else {
            self.min + (self.max - self.min) * position
        };
        self.clamp(value)
    }

    /// Display unit, if the kind has one.
    pub fn unit(&self) -> ParamUnit {
        match self.kind {
            ParamKind::Continuous { unit, .. } | ParamKind::Stepped { unit } => unit,
            ParamKind::Choice { .. } | ParamKind::Toggle => ParamUnit::None,
        }
    }
}
