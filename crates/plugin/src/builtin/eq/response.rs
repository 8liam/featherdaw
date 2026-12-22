//! Band coefficients, shared by the processor and the editor's curve.

use super::config::*;
use crate::builtin::dsp::{BUTTERWORTH_Q, Coeffs, PI, SPECTRUM_MAX_HZ, SPECTRUM_MIN_HZ};
use crate::layout::{CurvePoints, ValueOf};
use crate::param::ParamId;

/// The settings of one band.
#[derive(Debug, Clone, Copy)]
pub(super) struct BandSettings {
    pub(super) kind: BandKind,
    pub(super) freq: f64,
    pub(super) gain: f64,
    pub(super) q: f64,
    /// Index into `SLOPE_LABELS`.
    pub(super) slope: usize,
}

impl BandSettings {
    /// The 2-pole stages this band runs.
    pub(super) fn stages(&self) -> usize {
        if self.kind.has_slope() {
            (self.slope + 1).min(MAX_STAGES)
        } else {
            1
        }
    }

    /// Coefficients of each stage; only the first `stages()` are used. A
    /// steeper cut is a Butterworth cascade with its Qs scaled by the band's.
    pub(super) fn coeffs(&self, rate: f64) -> [Coeffs; MAX_STAGES] {
        let stages = self.stages();
        let mut coeffs = [Coeffs::IDENTITY; MAX_STAGES];
        for (index, stage) in coeffs.iter_mut().take(stages).enumerate() {
            let q = if stages == 1 {
                self.q
            } else {
                let order = 2 * stages;
                let angle = (2 * index + 1) as f64 * PI / (2 * order) as f64;
                self.q / BUTTERWORTH_Q / (2.0 * angle.sin())
            };
            *stage = match self.kind {
                BandKind::HighPass => Coeffs::high_pass(self.freq, q, rate),
                BandKind::LowShelf => Coeffs::low_shelf(self.freq, self.q, self.gain, rate),
                BandKind::Peak => Coeffs::peaking(self.freq, self.q, self.gain, rate),
                BandKind::HighShelf => Coeffs::high_shelf(self.freq, self.q, self.gain, rate),
                BandKind::LowPass => Coeffs::low_pass(self.freq, q, rate),
                BandKind::BandPass => Coeffs::band_pass(self.freq, self.q, rate),
                BandKind::Notch => Coeffs::notch(self.freq, self.q, rate),
            };
        }
        coeffs
    }
}

/// The settings of band `index` from parameter values.
pub(super) fn band_from_values(index: usize, value: ValueOf<'_>) -> (BandSettings, bool) {
    let base = index as u32 * BAND_STRIDE;
    let at = |offset| value(ParamId(base + offset));
    let settings = BandSettings {
        kind: BandKind::from_value(at(TYPE)),
        freq: at(FREQ),
        gain: at(GAIN),
        q: at(Q),
        slope: at(SLOPE).round().clamp(0.0, (MAX_STAGES - 1) as f64) as usize,
    };
    (settings, at(ON) >= 0.5)
}

/// The whole EQ's response, log frequency against gain over the gain range.
pub(in crate::builtin) fn response_curve(value: ValueOf<'_>) -> CurvePoints {
    let bands: Vec<[Coeffs; MAX_STAGES]> = (0..BANDS.len())
        .filter_map(|index| {
            let (settings, on) = band_from_values(index, value);
            on.then(|| {
                let mut coeffs = settings.coeffs(CURVE_RATE);
                coeffs[settings.stages()..].fill(Coeffs::IDENTITY);
                coeffs
            })
        })
        .collect();
    let output = value(ParamId(OUTPUT));
    let ratio = SPECTRUM_MAX_HZ / SPECTRUM_MIN_HZ;
    (0..CURVE_POINTS)
        .map(|point| {
            let x = point as f64 / (CURVE_POINTS - 1) as f64;
            let freq = SPECTRUM_MIN_HZ * ratio.powf(x);
            let gain: f64 = bands
                .iter()
                .flatten()
                .map(|stage| stage.magnitude(freq, CURVE_RATE))
                .product();
            let db = 20.0 * gain.max(1.0e-9).log10() + output;
            let y = (db - GAIN_RANGE.0) / (GAIN_RANGE.1 - GAIN_RANGE.0);
            [x as f32, y.clamp(0.0, 1.0) as f32]
        })
        .collect()
}
