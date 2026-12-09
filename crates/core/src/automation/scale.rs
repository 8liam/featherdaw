//! Mapping between envelope values (0.0 to 1.0) and plain target values.

use studio_plugin::ParamDescriptor;

/// How an envelope value becomes a target value.
#[derive(Debug, Clone, PartialEq)]
pub enum AutomationScale {
    /// A straight line from `min` at 0.0 to `max` at 1.0.
    Linear {
        /// Value at 0.0.
        min: f64,
        /// Value at 1.0.
        max: f64,
    },
    /// The parameter's own knob mapping, so log ranges and choices behave.
    Param(ParamDescriptor),
}

impl AutomationScale {
    /// The plain value at an envelope value.
    pub fn to_plain(&self, normalized: f64) -> f64 {
        let normalized = normalized.clamp(0.0, 1.0);
        match self {
            Self::Linear { min, max } => min + (max - min) * normalized,
            Self::Param(param) => param.from_normalized(normalized),
        }
    }

    /// The envelope value of a plain value.
    pub fn to_normalized(&self, plain: f64) -> f64 {
        match self {
            Self::Linear { min, max } if max > min => ((plain - min) / (max - min)).clamp(0.0, 1.0),
            Self::Linear { .. } => 0.0,
            Self::Param(param) => param.to_normalized(plain),
        }
    }
}
