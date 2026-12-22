//! What Tideline's editor draws: band positions and response curves from
//! parameter values, using the filters the processor runs.

use super::config::*;
use super::design::{Curve, phi};
use crate::builtin::dsp::{SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ};
use crate::layout::{CurvePoints, ValueOf};
use crate::param::ParamId;

pub use super::config::{
    BANDS, Channel, Dynamics, FREQ_RANGE, GAIN_RANGE, GRAPH_DB, Q_RANGE, Shape,
};

/// A band parameter the graph moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The on switch.
    On,
    /// Frequency in Hz.
    Frequency,
    /// Gain in dB.
    Gain,
    /// Q.
    Q,
}

/// Id of parameter `param` of band `band`.
pub(super) const fn band_id(band: usize, param: u32) -> u32 {
    BAND_BASE + band as u32 * BAND_STRIDE + param
}

/// The parameter `field` of band `band`, counted from 0.
pub const fn param_id(band: usize, field: Field) -> ParamId {
    let param = match field {
        Field::On => ON,
        Field::Frequency => FREQ,
        Field::Gain => GAIN,
        Field::Q => Q,
    };
    ParamId(band_id(band, param))
}

/// One band as the graph shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandView {
    /// Whether it is switched on.
    pub on: bool,
    /// What it does.
    pub shape: Shape,
    /// Where it sits, in Hz.
    pub freq: f64,
    /// Static gain in dB; 0 for shapes without one.
    pub gain: f64,
    /// Q.
    pub q: f64,
    /// What part of the signal it works on.
    pub channel: Channel,
    /// When its gain moves. Off for shapes without a gain.
    pub dynamics: Dynamics,
    /// Most the dynamics move the gain, in dB.
    pub range: f64,
    slope: usize,
}

impl BandView {
    /// Reads band `band` from parameter values.
    pub fn read(band: usize, value: ValueOf<'_>) -> Self {
        let at = |param| value(ParamId(band_id(band, param)));
        let shape = Shape::from_value(at(SHAPE));
        let has_gain = shape.has_gain();
        Self {
            on: at(ON) >= 0.5,
            shape,
            freq: at(FREQ),
            gain: if has_gain { at(GAIN) } else { 0.0 },
            q: at(Q),
            channel: Channel::from_value(at(CHANNEL)),
            dynamics: if has_gain {
                Dynamics::from_value(at(DYNAMICS))
            } else {
                Dynamics::Off
            },
            range: at(RANGE),
            slope: choice_index(at(SLOPE), MAX_STAGES),
        }
    }
}

/// Every band.
pub fn bands(value: ValueOf<'_>) -> [BandView; BANDS] {
    std::array::from_fn(|band| BandView::read(band, value))
}

/// Graph position of a frequency, 0 to 1.
pub fn freq_to_x(freq: f64) -> f64 {
    (freq / SPECTRUM_MIN_HZ).ln() / (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ).ln()
}

/// Frequency at a graph position, 0 to 1.
pub fn x_to_freq(x: f64) -> f64 {
    SPECTRUM_MIN_HZ * (SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ).powf(x.clamp(0.0, 1.0))
}

/// Graph position of a gain in dB, 0 at the bottom to 1.
pub fn gain_to_y(gain_db: f64) -> f64 {
    ((gain_db + GRAPH_DB) / (2.0 * GRAPH_DB)).clamp(0.0, 1.0)
}

/// Gain in dB at a graph position.
pub fn y_to_gain(y: f64) -> f64 {
    y.clamp(0.0, 1.0) * 2.0 * GRAPH_DB - GRAPH_DB
}

/// The response in dB at `freq` of the bands that are on, with their gains
/// moved by `offsets` dB, for the mid signal or, with `side`, the side one.
pub fn response_db(bands: &[BandView], offsets: &[f32], side: bool, freq: f64, rate: f64) -> f64 {
    powers(bands, offsets, side, rate)
        .iter()
        .map(|power| 10.0 * power.at(phi(freq, rate)).max(f64::MIN_POSITIVE).log10())
        .sum()
}

/// `response_db` across the graph.
pub fn response(bands: &[BandView], offsets: &[f32], side: bool, rate: f64) -> CurvePoints {
    let rate = if rate > 0.0 { rate } else { CURVE_RATE };
    let powers = powers(bands, offsets, side, rate);
    (0..CURVE_POINTS)
        .map(|point| {
            let x = point as f64 / (CURVE_POINTS - 1) as f64;
            let phi = phi(x_to_freq(x).min(rate / 2.0), rate);
            let power: f64 = powers.iter().map(|power| power.at(phi)).product();
            let db = 10.0 * power.max(f64::MIN_POSITIVE).log10();
            [x as f32, gain_to_y(db) as f32]
        })
        .collect()
}

fn powers(bands: &[BandView], offsets: &[f32], side: bool, rate: f64) -> Vec<super::design::Power> {
    bands
        .iter()
        .enumerate()
        .filter(|(_, band)| band.on && band.channel.planes()[usize::from(side)])
        .flat_map(|(index, band)| {
            let offset = offsets.get(index).copied().unwrap_or(0.0);
            let curve = Curve {
                shape: band.shape,
                freq: band.freq,
                q: band.q,
                gain: band.gain + f64::from(offset),
                slope: band.slope,
            };
            let stages = curve.stages();
            curve
                .sections(rate)
                .into_iter()
                .take(stages)
                .map(|section| section.power())
        })
        .collect()
}

/// The mid response at rest, for the generic editor.
pub(super) fn static_response(value: ValueOf<'_>) -> CurvePoints {
    response(&bands(value), &[], false, CURVE_RATE)
}
