//! Parameter types.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

/// Identifies a parameter within one processor. Must stay the same across
/// versions of the processor, since projects save values by id.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct ParamId(pub u32);

/// Unit used to display a value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamUnit {
    /// A bare number.
    #[default]
    None,
    /// Decibels.
    Decibels,
    /// Hertz, shown as kHz from 1000.
    Hertz,
    /// Milliseconds, shown as seconds from 1000.
    Milliseconds,
    /// Stored as 0.0 to 1.0, shown as 0 to 100%.
    Percent,
    /// Semitones.
    Semitones,
}

/// How knob travel maps to the value range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParamCurve {
    /// Even steps across the range.
    #[default]
    Linear,
    /// Even ratios across the range, for frequencies and times. Needs `min > 0`.
    Logarithmic,
}

/// What kind of values a parameter takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParamKind {
    /// Any value in the range.
    Continuous {
        /// Display unit.
        unit: ParamUnit,
        /// Knob mapping.
        curve: ParamCurve,
    },
    /// Whole numbers in the range.
    Stepped {
        /// Display unit.
        unit: ParamUnit,
    },
    /// One of several named choices; the value is the index from `min`.
    Choice {
        /// One label per value, starting at `min`.
        labels: Vec<Cow<'static, str>>,
    },
    /// Off (0.0) or on (1.0).
    Toggle,
}

/// Describes one parameter to the host and the generic editor. Values are
/// plain numbers in `min..=max`, never normalized, as in CLAP.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDescriptor {
    /// Stable id.
    pub id: ParamId,
    /// Display name.
    pub name: Cow<'static, str>,
    /// Lowest value.
    pub min: f64,
    /// Highest value.
    pub max: f64,
    /// Value of a fresh instance.
    pub default: f64,
    /// Value type and display.
    pub kind: ParamKind,
}
