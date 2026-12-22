//! Wire forms of a Weave chain: what flows through a cable and the curve of
//! a macro.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_plugin::chain::{MacroCurve, Port};

// Tool schemas carry doc comments, so names that explain themselves have a
// plain comment instead.

/// Signal of a cable end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PortSpec {
    // Stereo audio.
    Audio,
    // The track's key signal, or the sidechain input of a plugin.
    Sidechain,
    // Note events.
    Notes,
}

// How a macro travels over its range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MacroCurveSpec {
    // Evenly.
    #[default]
    Linear,
    // Little at first, then fast.
    SlowStart,
    // Fast at first, then little.
    FastStart,
    // Slow at both ends.
    Smooth,
}

impl From<PortSpec> for Port {
    fn from(port: PortSpec) -> Self {
        match port {
            PortSpec::Audio => Self::Audio,
            PortSpec::Sidechain => Self::Sidechain,
            PortSpec::Notes => Self::Notes,
        }
    }
}

impl From<Port> for PortSpec {
    fn from(port: Port) -> Self {
        match port {
            Port::Audio => Self::Audio,
            Port::Sidechain => Self::Sidechain,
            Port::Notes => Self::Notes,
        }
    }
}

impl From<MacroCurveSpec> for MacroCurve {
    fn from(curve: MacroCurveSpec) -> Self {
        match curve {
            MacroCurveSpec::Linear => Self::Linear,
            MacroCurveSpec::SlowStart => Self::SlowStart,
            MacroCurveSpec::FastStart => Self::FastStart,
            MacroCurveSpec::Smooth => Self::Smooth,
        }
    }
}

impl From<MacroCurve> for MacroCurveSpec {
    fn from(curve: MacroCurve) -> Self {
        match curve {
            MacroCurve::Linear => Self::Linear,
            MacroCurve::SlowStart => Self::SlowStart,
            MacroCurve::FastStart => Self::FastStart,
            MacroCurve::Smooth => Self::Smooth,
        }
    }
}
