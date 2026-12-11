//! Range checks of controller settings and links that need no project.

use crate::config::{
    LFO_AMOUNT_RANGE, LFO_SPEED_RANGE_HZ, LFO_SYNC_RANGE_BEATS, LINK_CURVE_RANGE, LINK_VALUE_RANGE,
    MAX_ENVELOPE_CONTROLLER_POINTS, MAX_ENVELOPE_CONTROLLER_TICKS, MAX_PEAK_CONTROLLER_TARGETS,
    PEAK_TENSION_RANGE, PEAK_TIME_RANGE_MS, PEAK_VOLUME_RANGE,
};

use super::formula::parse_formula;
use super::types::*;

fn within(value: f32, (min, max): (f32, f32)) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

fn knob(value: f32) -> bool {
    within(value, LINK_VALUE_RANGE)
}

impl Lfo {
    /// Whether every setting is in range.
    pub fn is_valid(&self) -> bool {
        within(self.speed_hz, LFO_SPEED_RANGE_HZ)
            && within(self.amount, LFO_AMOUNT_RANGE)
            && self
                .sync_beats
                .is_none_or(|beats| within(beats, LFO_SYNC_RANGE_BEATS))
    }
}

impl PeakSettings {
    /// Whether every setting except the source is in range.
    pub fn is_valid(&self) -> bool {
        knob(self.base)
            && within(self.volume, PEAK_VOLUME_RANGE)
            && within(self.tension, PEAK_TENSION_RANGE)
            && within(self.attack_ms, PEAK_TIME_RANGE_MS)
            && within(self.release_ms, PEAK_TIME_RANGE_MS)
            && self.lfo.is_valid()
    }
}

impl EnvelopeSettings {
    /// Whether the points are sorted, in range and within the limits, and
    /// the sustain point exists.
    pub fn is_valid(&self) -> bool {
        let points = &self.points;
        !points.is_empty()
            && points.len() <= MAX_ENVELOPE_CONTROLLER_POINTS
            && points.windows(2).all(|pair| pair[0].time <= pair[1].time)
            && points.iter().all(|point| {
                knob(point.value)
                    && within(point.tension, PEAK_TENSION_RANGE)
                    && point.time.0 <= MAX_ENVELOPE_CONTROLLER_TICKS
            })
            && self
                .sustain
                .is_none_or(|index| usize::from(index) < points.len())
            && self.lfo.is_valid()
    }
}

impl ControllerKind {
    /// Whether every setting that needs no project is valid. Sources and
    /// channels are checked against the project elsewhere.
    pub fn is_valid(&self) -> bool {
        match self {
            Self::Peak(peak) => peak.is_valid(),
            Self::Envelope(envelope) => envelope.is_valid(),
            Self::Keyboard(keyboard) => keyboard.key_low < keyboard.key_high,
            Self::Formula(formula) => {
                knob(formula.a)
                    && knob(formula.b)
                    && knob(formula.c)
                    && parse_formula(&formula.expression).is_ok()
            }
            Self::Xy(xy) => knob(xy.x) && knob(xy.y),
        }
    }
}

impl TargetLink {
    /// Whether the range and curve are valid for a controller of `kind`.
    pub fn is_valid(&self, kind: ControllerKindTag) -> bool {
        self.output < kind.outputs()
            && knob(self.min)
            && knob(self.max)
            && within(self.curve, LINK_CURVE_RANGE)
    }
}

/// Whether `targets` fit a controller of `kind`: within the count limit,
/// each target once, every link valid.
pub fn targets_valid(kind: ControllerKindTag, targets: &[TargetLink]) -> bool {
    targets.len() <= MAX_PEAK_CONTROLLER_TARGETS
        && targets.iter().all(|link| link.is_valid(kind))
        && !targets.iter().enumerate().any(|(index, link)| {
            targets[..index]
                .iter()
                .any(|other| other.target == link.target)
        })
}
