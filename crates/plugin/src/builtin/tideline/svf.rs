//! A section run as a trapezoidal state-variable filter. Its state is the
//! signal itself rather than past outputs, so coefficients can change every
//! few frames without clicks or bursts.

use super::config::STATE_FLOOR;
use super::design::Section;

/// Coefficients of the filter core and the mix of its three outputs.
#[derive(Debug, Clone, Copy)]
pub(super) struct Coefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    input: f64,
    pub(super) band: f64,
    pub(super) low: f64,
}

impl Coefficients {
    pub(super) const IDENTITY: Self = Self {
        a1: 1.0,
        a2: 0.0,
        a3: 0.0,
        input: 1.0,
        band: 0.0,
        low: 0.0,
    };

    /// The filter with the same transfer function as `section`.
    pub(super) fn new(section: &Section) -> Self {
        let [b0, b1, b2] = section.b;
        let [a1, a2] = section.a;
        let dc = 1.0 + a1 + a2;
        let nyquist = 1.0 - a1 + a2;
        let g = (dc / nyquist).sqrt();
        let k = 2.0 * g * (1.0 - a2) / dc;
        let low = (b0 + b1 + b2) / dc;
        let band = 2.0 * g * (b0 - b2) / dc;
        let high = (b0 - b1 + b2) / nyquist;
        Self::core(g, k, [high, band, low])
    }

    /// The core at `g = tan(w/2)` and damping `k`, mixing its high, band and
    /// low outputs by `mix`.
    pub(super) fn core(g: f64, k: f64, mix: [f64; 3]) -> Self {
        let [high, band, low] = mix;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            input: high,
            band: band - high * k,
            low: low - high,
        }
    }
}

/// Memory of one filter channel.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Svf {
    pub(super) band: f64,
    pub(super) low: f64,
}

impl Svf {
    #[inline]
    pub(super) fn process(&mut self, c: &Coefficients, x: f64) -> f64 {
        let drive = x - self.low;
        let band = c.a1 * self.band + c.a2 * drive;
        let low = self.low + c.a2 * self.band + c.a3 * drive;
        self.band = 2.0 * band - self.band;
        self.low = 2.0 * low - self.low;
        c.input * x + c.band * band + c.low * low
    }

    /// Zeroes memory that has decayed to nothing.
    pub(super) fn flush(&mut self) {
        if self.band.abs() < STATE_FLOOR {
            self.band = 0.0;
        }
        if self.low.abs() < STATE_FLOOR {
            self.low = 0.0;
        }
    }
}
