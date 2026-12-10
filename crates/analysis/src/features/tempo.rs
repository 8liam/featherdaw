//! Tempo from the autocorrelation of the onset envelope.

use crate::config::{
    BPM_PRIOR_CENTER, BPM_PRIOR_OCTAVES, BPM_SECOND_PERIOD_WEIGHT, BPM_STEP, EPSILON, MAX_BPM,
    MIN_BPM, TEMPO_MIN_CONFIDENCE, TEMPO_REFINE_PERIODS, TEMPO_REFINE_SEARCH, TEMPO_SMOOTH_RADIUS,
};
use crate::types::TempoEstimate;

/// Seconds per minute.
const SECS_PER_MINUTE: f32 = 60.0;

/// Tempo guess from an onset envelope sampled every `hop_secs`.
///
/// Method: smooth the envelope with a short triangle so peaks between
/// frames still overlap, remove its mean, autocorrelate only over the lags of
/// `MIN_BPM..=MAX_BPM` and their double, then score every candidate on a
/// 0.05 BPM grid as `acf(period) + 0.5 * acf(2 * period)` with linear
/// interpolation between lags. The winner is refined by a parabolic fit
/// of the peak near four periods, divided by four. A log-normal prior centred on 120 BPM (one
/// octave wide) breaks the tie between a tempo and its half or double, so
/// 70 BPM material may read as 140 and 190 BPM as 95. Confidence is
/// `acf(period) / acf(0)`, clamped to 0..1. Swing, tempo changes and
/// beatless audio give low confidence; below `TEMPO_MIN_CONFIDENCE` this
/// returns `None`.
pub fn estimate_tempo(envelope: &[f32], hop_secs: f32) -> Option<TempoEstimate> {
    if hop_secs <= 0.0 || envelope.len() < 2 {
        return None;
    }
    let smoothed = smooth(envelope);
    let mean = smoothed.iter().sum::<f32>() / smoothed.len() as f32;
    let centred: Vec<f32> = smoothed.iter().map(|value| value - mean).collect();
    let max_lag = (TEMPO_REFINE_PERIODS as f32 * lag_for(MIN_BPM, hop_secs)).ceil() as usize
        + TEMPO_REFINE_SEARCH
        + 1;
    let acf = Autocorrelation::new(&centred, max_lag)?;

    let steps = ((MAX_BPM - MIN_BPM) / BPM_STEP).round() as usize;
    let (coarse, _) = (0..=steps)
        .map(|step| MIN_BPM + step as f32 * BPM_STEP)
        .map(|bpm| {
            let lag = lag_for(bpm, hop_secs);
            let score = acf.at(lag) + BPM_SECOND_PERIOD_WEIGHT * acf.at(2.0 * lag);
            (bpm, score * prior(bpm))
        })
        .fold((MIN_BPM, f32::MIN), |best, next| {
            if next.1 > best.1 { next } else { best }
        });
    let lag = acf.refine(lag_for(coarse, hop_secs));
    let bpm = (SECS_PER_MINUTE / (lag * hop_secs)).clamp(MIN_BPM, MAX_BPM);
    let confidence = acf.at(lag).clamp(0.0, 1.0);
    (confidence >= TEMPO_MIN_CONFIDENCE).then_some(TempoEstimate { bpm, confidence })
}

/// Envelope frames per beat at `bpm`.
fn lag_for(bpm: f32, hop_secs: f32) -> f32 {
    SECS_PER_MINUTE / (bpm * hop_secs)
}

/// Triangle-weighted moving average, so interpolated lags see a smooth peak.
fn smooth(envelope: &[f32]) -> Vec<f32> {
    let radius = TEMPO_SMOOTH_RADIUS as isize;
    (0..envelope.len() as isize)
        .map(|centre| {
            (-radius..=radius)
                .filter_map(|offset| {
                    let index = usize::try_from(centre + offset).ok()?;
                    let weight = (radius + 1 - offset.abs()) as f32;
                    envelope.get(index).map(|value| value * weight)
                })
                .sum()
        })
        .collect()
}

fn prior(bpm: f32) -> f32 {
    let octaves = (bpm / BPM_PRIOR_CENTER).log2() / BPM_PRIOR_OCTAVES;
    (-0.5 * octaves * octaves).exp()
}

/// Autocorrelation normalized by lag zero, for lags `0..=max_lag`.
struct Autocorrelation(Vec<f32>);

impl Autocorrelation {
    fn new(signal: &[f32], max_lag: usize) -> Option<Autocorrelation> {
        let energy: f32 = signal.iter().map(|value| value * value).sum();
        if energy <= EPSILON {
            return None;
        }
        let values = (0..=max_lag.min(signal.len() - 1))
            .map(|lag| {
                let sum: f32 = signal.iter().zip(&signal[lag..]).map(|(a, b)| a * b).sum();
                sum / energy
            })
            .collect();
        Some(Autocorrelation(values))
    }

    /// Sub-lag position of the peak near `lag`, using the highest multiple of
    /// it that fits. Returns `lag` unchanged when no peak is found.
    fn refine(&self, lag: f32) -> f32 {
        for periods in (1..=TEMPO_REFINE_PERIODS).rev() {
            let expected = (lag * periods as f32).round() as usize;
            let low = expected.saturating_sub(TEMPO_REFINE_SEARCH).max(1);
            let high = expected + TEMPO_REFINE_SEARCH;
            if high + 1 >= self.0.len() {
                continue;
            }
            let Some(peak) = (low..=high).max_by(|a, b| self.0[*a].total_cmp(&self.0[*b])) else {
                continue;
            };
            let (left, centre, right) = (self.0[peak - 1], self.0[peak], self.0[peak + 1]);
            let curvature = left - 2.0 * centre + right;
            let offset = if curvature < 0.0 {
                (0.5 * (left - right) / curvature).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            return (peak as f32 + offset) / periods as f32;
        }
        lag
    }

    /// Linearly interpolated value at a fractional lag; zero past the end.
    fn at(&self, lag: f32) -> f32 {
        let below = lag.floor() as usize;
        let fraction = lag - lag.floor();
        let value = |index: usize| self.0.get(index).copied().unwrap_or(0.0);
        value(below) * (1.0 - fraction) + value(below + 1) * fraction
    }
}
