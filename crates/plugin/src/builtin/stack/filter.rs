//! The voice filters: a four-pole ladder low-pass, the shared state-variable
//! filter for the two-pole types, and a three-band vowel formant filter.

use std::f64::consts::PI;

use super::super::instrument::{Filter, FilterState};
use super::config::*;

/// Filter types, in `FILTER_TYPES` order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Off,
    Ladder,
    LowPass,
    HighPass,
    BandPass,
    Formant,
}

impl Kind {
    pub(super) fn from_choice(choice: f64) -> Self {
        match choice as usize {
            1 => Self::Ladder,
            2 => Self::LowPass,
            3 => Self::HighPass,
            4 => Self::BandPass,
            5 => Self::Formant,
            _ => Self::Off,
        }
    }
}

/// A cheap tanh, exact enough for saturation inside -3..3 and flat beyond.
pub(super) fn soft(x: f64) -> f64 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// Coefficients for one filter, refreshed at control rate.
#[derive(Clone, Copy)]
pub(super) struct Coeffs {
    kind: Kind,
    /// Ladder one-pole gain G = g / (1 + g) and feedback.
    gain: f64,
    feedback: f64,
    svf: Filter,
    formants: [Filter; 3],
    drive: f64,
    drive_makeup: f64,
}

impl Coeffs {
    pub(super) fn new(kind: Kind, cutoff: f64, resonance: f64, drive: f64, rate: f64) -> Self {
        let resonance = resonance.clamp(0.0, 1.0);
        let cutoff = cutoff.clamp(MIN_CUTOFF, rate * MAX_CUTOFF_RATIO);
        let damping = SVF_DAMPING.0 + (SVF_DAMPING.1 - SVF_DAMPING.0) * resonance;
        let identity = Filter::new(cutoff, damping, rate);
        let mut coeffs = Self {
            kind,
            gain: 0.0,
            feedback: 0.0,
            svf: identity,
            formants: [identity; 3],
            drive: 1.0 + drive.clamp(0.0, 1.0) * DRIVE_GAIN,
            drive_makeup: 1.0 / (1.0 + drive.clamp(0.0, 1.0) * DRIVE_GAIN).sqrt(),
        };
        match kind {
            Kind::Ladder => {
                let g = (PI * cutoff / rate).tan();
                coeffs.gain = g / (1.0 + g);
                coeffs.feedback = resonance * LADDER_MAX_FEEDBACK;
            }
            Kind::Formant => {
                let (low, high) = FORMANT_SPAN;
                let position = ((cutoff / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
                    * (VOWELS.len() - 1) as f64;
                let index = (position as usize).min(VOWELS.len() - 2);
                let blend = position - index as f64;
                let narrow = damping * FORMANT_DAMPING;
                coeffs.formants = std::array::from_fn(|band| {
                    let hz = VOWELS[index][band] * (1.0 - blend) + VOWELS[index + 1][band] * blend;
                    Filter::new(hz, narrow, rate)
                });
            }
            _ => {}
        }
        coeffs
    }
}

/// Memory of one filter on one channel.
#[derive(Clone, Copy, Default)]
pub(super) struct FilterMemory {
    ladder: [f64; 4],
    svf: FilterState,
    formants: [FilterState; 3],
}

impl FilterMemory {
    pub(super) fn process(&mut self, input: f64, coeffs: &Coeffs) -> f64 {
        let input = if coeffs.drive > 1.0 {
            soft(input * coeffs.drive) * coeffs.drive_makeup
        } else {
            input
        };
        match coeffs.kind {
            Kind::Off => input,
            Kind::Ladder => self.ladder(input, coeffs),
            Kind::LowPass => self.svf.next(input, coeffs.svf, SVF_LOW),
            Kind::HighPass => self.svf.next(input, coeffs.svf, SVF_HIGH),
            Kind::BandPass => self.svf.next(input, coeffs.svf, SVF_BAND),
            Kind::Formant => self
                .formants
                .iter_mut()
                .zip(coeffs.formants)
                .zip(FORMANT_GAINS)
                .map(|((memory, filter), gain)| memory.next(input, filter, SVF_BAND) * gain)
                .sum(),
        }
    }

    /// Four trapezoidal one-poles with the feedback solved for this frame,
    /// saturated where it enters the cascade.
    fn ladder(&mut self, input: f64, coeffs: &Coeffs) -> f64 {
        let g = coeffs.gain;
        let k = coeffs.feedback;
        let b = 1.0 - g;
        let s = &mut self.ladder;
        // Output of the cascade with zero input, from the stage memories.
        let rest = g * g * g * b * s[0] + g * g * b * s[1] + g * b * s[2] + b * s[3];
        let g4 = g * g * g * g;
        let input = input * (1.0 + k * LADDER_MAKEUP);
        let estimate = (g4 * input + rest) / (1.0 + k * g4);
        let mut stage = soft(input - k * estimate);
        for memory in s.iter_mut() {
            let v = (stage - *memory) * g;
            stage = v + *memory;
            *memory = stage + v;
        }
        stage
    }
}
