//! Band filters designed to follow their analog prototype up to Nyquist.
//!
//! A bilinear-transform biquad squeezes everything towards Nyquist, so a bell
//! at 12 kHz comes out narrower than the same bell at 1 kHz. Here the poles
//! come from the prototype's impulse response and the zeros are solved so the
//! magnitude is exact at DC, at Nyquist and at the band's frequency (after
//! M. Vicanek, "Matched Second Order Digital Filters", 2016).

use std::f64::consts::PI;

use super::config::*;
use crate::builtin::dsp::BUTTERWORTH_Q;

/// Second-order digital filter, `a0` being 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Section {
    pub(super) b: [f64; 3],
    pub(super) a: [f64; 2],
}

/// The squared magnitude of a section as two quadratics in `sin^2(w/2)`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Power {
    num: [f64; 3],
    den: [f64; 3],
}

/// Weights of a squared polynomial at DC, Nyquist and in between.
fn squares(p: [f64; 3]) -> [f64; 3] {
    [
        (p[0] + p[1] + p[2]).powi(2),
        (p[0] - p[1] + p[2]).powi(2),
        -4.0 * p[0] * p[2],
    ]
}

/// `squares` evaluated at `phi = sin^2(w/2)`.
#[inline]
fn at(weights: &[f64; 3], phi: f64) -> f64 {
    let rest = 1.0 - phi;
    weights[0] * rest + weights[1] * phi + weights[2] * 4.0 * phi * rest
}

/// `sin^2(w/2)` of a frequency.
pub(super) fn phi(freq: f64, rate: f64) -> f64 {
    (PI * freq / rate).sin().powi(2)
}

impl Power {
    /// Squared magnitude at `phi`.
    #[inline]
    pub(super) fn at(&self, phi: f64) -> f64 {
        (at(&self.num, phi) / at(&self.den, phi).max(f64::MIN_POSITIVE)).max(0.0)
    }
}

/// An analog second-order prototype with its frequency at 1, as the `s^2`,
/// `s` and constant terms.
struct Prototype {
    num: [f64; 3],
    den: [f64; 3],
}

impl Prototype {
    /// Squared magnitude at `x` times the band's frequency.
    fn power(&self, x: f64) -> f64 {
        let of = |p: &[f64; 3]| (p[2] - p[0] * x * x).powi(2) + (p[1] * x).powi(2);
        of(&self.num) / of(&self.den)
    }

    /// Denominator of the digital section with the prototype's poles at `w`
    /// radians per sample.
    fn poles(&self, w: f64) -> [f64; 2] {
        let [d2, d1, d0] = self.den;
        let natural = (w * (d0 / d2).sqrt()).min(MAX_POLE);
        let damping = d1 / (2.0 * (d0 * d2).sqrt());
        let a1 = if damping <= 1.0 {
            let turn = natural * (1.0 - damping * damping).sqrt();
            -2.0 * (-damping * natural).exp() * turn.cos()
        } else {
            let spread = (damping * damping - 1.0).sqrt();
            -((natural * (spread - damping)).exp() + (-natural * (spread + damping)).exp())
        };
        [a1, (-2.0 * damping * natural).exp()]
    }

    /// The digital section, exact at DC, Nyquist and `w`.
    fn matched(&self, w: f64) -> Section {
        let a = self.poles(w);
        let den = squares([1.0, a[0], a[1]]);
        let dc = den[0] * self.power(0.0);
        let nyquist = den[1] * self.power(PI / w);
        let pin = w.min(MAX_PIN);
        let phi = (pin / 2.0).sin().powi(2);
        let middle = self.power(pin / w) * at(&den, phi);
        let cross = (middle - dc * (1.0 - phi) - nyquist * phi) / (4.0 * phi * (1.0 - phi));
        let sum = (dc.sqrt() + nyquist.sqrt()) / 2.0;
        let cross = cross.max(-ZERO_MARGIN * sum * sum);
        let b0 = (sum + (sum * sum + cross).sqrt()) / 2.0;
        let b1 = (dc.sqrt() - nyquist.sqrt()) / 2.0;
        Section {
            b: [b0, b1, -cross / (4.0 * b0)],
            a,
        }
    }
}

impl Section {
    pub(super) const IDENTITY: Self = Self {
        b: [1.0, 0.0, 0.0],
        a: [0.0, 0.0],
    };

    pub(super) fn power(&self) -> Power {
        Power {
            num: squares(self.b),
            den: squares([1.0, self.a[0], self.a[1]]),
        }
    }

    /// `gain / self`. The zeros of `matched` are inside the unit circle, so
    /// the result is stable.
    fn inverse(self, gain: f64) -> Self {
        let [b0, b1, b2] = self.b;
        let scale = gain / b0;
        Self {
            b: [scale, scale * self.a[0], scale * self.a[1]],
            a: [b1 / b0, b2 / b0],
        }
    }

    fn scaled(mut self, gain: f64) -> Self {
        self.b.iter_mut().for_each(|b| *b *= gain);
        self
    }

    /// A boosting bell or its exact mirror image.
    fn bell(w: f64, q: f64, gain_db: f64) -> Self {
        let amp = 10.0_f64.powf(gain_db.abs() / 40.0);
        let boost = Prototype {
            num: [1.0, amp / q, 1.0],
            den: [1.0, 1.0 / (amp * q), 1.0],
        }
        .matched(w);
        if gain_db < 0.0 {
            boost.inverse(1.0)
        } else {
            boost
        }
    }

    /// Every shelf is built from the boosting low shelf, the one whose poles
    /// stay below its frequency: a cut is its inverse, and a high shelf is
    /// the opposite low shelf moved up or down.
    fn shelf(w: f64, q: f64, gain_db: f64, high: bool) -> Self {
        let amp = 10.0_f64.powf(gain_db.abs() / 40.0);
        let slope = amp.sqrt() / q;
        let boost = Prototype {
            num: [amp, amp * slope, amp * amp],
            den: [amp, slope, 1.0],
        }
        .matched(w);
        let full = amp * amp;
        match (high, gain_db < 0.0) {
            (false, false) => boost,
            (false, true) => boost.inverse(1.0),
            (true, false) => boost.inverse(full),
            (true, true) => boost.scaled(1.0 / full),
        }
    }

    fn high_cut(w: f64, q: f64) -> Self {
        Prototype {
            num: [0.0, 0.0, 1.0],
            den: [1.0, 1.0 / q, 1.0],
        }
        .matched(w)
    }

    /// Both zeros at DC, and the magnitude exact at `w`.
    fn low_cut(w: f64, q: f64) -> Self {
        let prototype = Prototype {
            num: [1.0, 0.0, 0.0],
            den: [1.0, 1.0 / q, 1.0],
        };
        let a = prototype.poles(w);
        let phi = (w / 2.0).sin().powi(2);
        let level = prototype.power(1.0) * at(&squares([1.0, a[0], a[1]]), phi);
        let b0 = level.sqrt() / (4.0 * phi);
        Self {
            b: [b0, -2.0 * b0, b0],
            a,
        }
    }

    /// Zeros on the unit circle at `w`, unity at DC.
    fn notch(w: f64, q: f64) -> Self {
        let a = Prototype {
            num: [1.0, 0.0, 1.0],
            den: [1.0, 1.0 / q, 1.0],
        }
        .poles(w);
        let b0 = (1.0 + a[0] + a[1]) / (2.0 - 2.0 * w.cos());
        Self {
            b: [b0, -2.0 * b0 * w.cos(), b0],
            a,
        }
    }
}

/// Everything that decides a band's filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Curve {
    pub(super) shape: Shape,
    pub(super) freq: f64,
    pub(super) q: f64,
    /// Static plus dynamic gain in dB.
    pub(super) gain: f64,
    /// Index into `SLOPE_LABELS`.
    pub(super) slope: usize,
}

impl Curve {
    /// The 2-pole stages the band runs.
    pub(super) fn stages(&self) -> usize {
        if self.shape.has_slope() {
            (self.slope + 1).min(MAX_STAGES)
        } else {
            1
        }
    }

    /// The sections of the band; the ones past `stages()` do nothing. A
    /// steeper cut is a Butterworth cascade with its Qs scaled by the band's.
    pub(super) fn sections(&self, rate: f64) -> [Section; MAX_STAGES] {
        let freq = self.freq.clamp(FREQ_RANGE.0, rate * MAX_FREQ_RATIO);
        let w = 2.0 * PI * freq / rate;
        let q = self.q.clamp(Q_RANGE.0, Q_RANGE.1);
        let stages = self.stages();
        let mut sections = [Section::IDENTITY; MAX_STAGES];
        for (index, section) in sections.iter_mut().take(stages).enumerate() {
            let angle = (2 * index + 1) as f64 * PI / (4 * stages) as f64;
            let stage_q = q / BUTTERWORTH_Q / (2.0 * angle.sin());
            *section = match self.shape {
                Shape::Bell => Section::bell(w, q, self.gain),
                Shape::LowShelf => Section::shelf(w, q, self.gain, false),
                Shape::HighShelf => Section::shelf(w, q, self.gain, true),
                Shape::LowCut => Section::low_cut(w, stage_q),
                Shape::HighCut => Section::high_cut(w, stage_q),
                Shape::Notch => Section::notch(w, q),
            };
        }
        sections
    }
}
