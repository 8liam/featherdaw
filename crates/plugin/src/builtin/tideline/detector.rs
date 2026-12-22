//! The level detector and gain computer of one band.

use super::config::*;
use super::svf::{Coefficients, Svf};
use crate::builtin::dsp::{BUTTERWORTH_Q, lin_to_db};

/// Key channels a detector listens to: both sides, or mid or side alone.
const LANES: usize = 2;

/// Filters the key down to the band, then reads its envelope from the
/// signal and a copy turned by 90 degrees. The two together give the level
/// of a tone at the band's frequency without ripple, so fast attack and
/// release times do not distort low notes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Detector {
    filter: Coefficients,
    /// First-order all-pass that turns the key by 90 degrees.
    turn: f64,
    lanes: [Lane; LANES],
}

#[derive(Debug, Clone, Copy, Default)]
struct Lane {
    filter: Svf,
    turned: f64,
}

impl Detector {
    pub(super) const fn new() -> Self {
        Self {
            filter: Coefficients::IDENTITY,
            turn: 0.0,
            lanes: [Lane {
                filter: Svf {
                    band: 0.0,
                    low: 0.0,
                },
                turned: 0.0,
            }; LANES],
        }
    }

    /// Tunes the key filter to what a band changes: its centre for a bell,
    /// its shelf side for a shelf.
    pub(super) fn tune(&mut self, shape: Shape, freq: f64, q: f64, rate: f64) {
        let half_angle = |freq: f64| {
            let freq = freq.clamp(FREQ_RANGE.0 / 2.0, rate * MAX_FREQ_RATIO);
            (std::f64::consts::PI * freq / rate).tan()
        };
        let g = half_angle(freq);
        let (k, mix, turn_at) = match shape {
            Shape::LowShelf => (1.0 / BUTTERWORTH_Q, [0.0, 0.0, 1.0], freq / 2.0),
            Shape::HighShelf => (
                1.0 / BUTTERWORTH_Q,
                [1.0, 0.0, 0.0],
                (freq * 2.0).min(freq.max(rate / 4.0)),
            ),
            _ => (1.0 / q, [0.0, 1.0 / q, 0.0], freq),
        };
        self.filter = Coefficients::core(g, k, mix);
        let turn = half_angle(turn_at);
        self.turn = (turn - 1.0) / (turn + 1.0);
    }

    pub(super) fn reset(&mut self) {
        self.lanes = [Lane::default(); LANES];
    }

    pub(super) fn flush(&mut self) {
        for lane in &mut self.lanes {
            lane.filter.flush();
            if lane.turned.abs() < STATE_FLOOR {
                lane.turned = 0.0;
            }
        }
    }

    /// The level of the key in the band, in dBFS. A full-scale sine at the
    /// band's frequency reads 0.
    #[inline]
    pub(super) fn level(&mut self, channel: Channel, left: f64, right: f64) -> f32 {
        let power = match channel {
            Channel::Stereo => self.power(0, left).max(self.power(1, right)),
            Channel::Mid => self.power(0, (left + right) / 2.0),
            Channel::Side => self.power(0, (left - right) / 2.0),
        };
        lin_to_db(power.sqrt() as f32).max(DETECTOR_FLOOR_DB)
    }

    #[inline]
    fn power(&mut self, lane: usize, key: f64) -> f64 {
        let lane = &mut self.lanes[lane];
        let x = lane.filter.process(&self.filter, key);
        let turned = self.turn * x + lane.turned;
        lane.turned = x - self.turn * turned;
        x * x + turned * turned
    }
}

/// The static curve from level to gain change.
#[derive(Debug, Clone, Copy)]
pub(super) struct GainCurve {
    pub(super) mode: Dynamics,
    pub(super) threshold: f32,
    pub(super) ratio: f32,
    pub(super) range: f32,
}

impl GainCurve {
    /// The gain change in dB for a level in dBFS: past the threshold it
    /// grows by `1 - 1/ratio` dB per dB, up to the range.
    #[inline]
    pub(super) fn gain(&self, level: f32) -> f32 {
        let past = match self.mode {
            Dynamics::Off => return 0.0,
            Dynamics::Above => level - self.threshold,
            Dynamics::Below => self.threshold - level,
        };
        let past = if past <= -KNEE_DB / 2.0 {
            0.0
        } else if past < KNEE_DB / 2.0 {
            (past + KNEE_DB / 2.0).powi(2) / (2.0 * KNEE_DB)
        } else {
            past
        };
        let amount = (past * (1.0 - 1.0 / self.ratio)).min(self.range.abs());
        if self.range < 0.0 { -amount } else { amount }
    }
}
