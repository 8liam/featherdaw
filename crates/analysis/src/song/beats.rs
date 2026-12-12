//! Tempo, beat tracking and the downbeat phase.

use super::config::{
    BEAT_ACTIVE_FRACTION, BEAT_CUE_TOLERANCE, BEAT_MAX_PERIODS, BEAT_MIN_PERIODS, BEAT_TIGHTNESS,
    BPM_FIT_MAX_CHANGE, DEFAULT_BPM, DOWNBEAT_CHROMA_WEIGHT, DOWNBEAT_LOW_WEIGHT,
    DOWNBEAT_SNARE_WEIGHT, ENVELOPE_BAND_WEIGHTS, ENVELOPE_MEAN_SECS, MIN_FIT_BEATS, PEAK_QUANTILE,
};
use super::frames::{Chroma, ShortFrames};
use super::stats::{cosine, mean, quantile, unit, window_peak};
use crate::config::{EPSILON, SECS_PER_MINUTE};
use crate::features::estimate_tempo;

/// Beats found by the tracker, before the downbeat is chosen.
#[derive(Debug, Clone)]
pub(super) struct BeatTrack {
    /// Tempo, refined on the tracked beats.
    pub bpm: f32,
    /// 0 to 1.
    pub confidence: f32,
    /// Beat times in seconds.
    pub beats: Vec<f64>,
}

impl BeatTrack {
    /// Seconds per beat.
    pub fn period_secs(&self) -> f64 {
        f64::from(SECS_PER_MINUTE) / f64::from(self.bpm.max(EPSILON))
    }
}

/// Per-beat evidence for where bars start.
#[derive(Debug, Clone, Default)]
pub(super) struct BeatCues {
    /// Low-band onset at the beat.
    pub low: Vec<f32>,
    /// Noisy mid-band onset at the beat.
    pub snare: Vec<f32>,
    /// Chroma change from the previous beat, 0 to 1.
    pub chroma_change: Vec<f32>,
}

/// Onset envelope for tempo and beats: each band's flux over its own mean,
/// weighted so hats cannot outvote kick and snare.
pub(super) fn onset_envelope(short: &ShortFrames) -> Vec<f32> {
    let scale = |band: &[f32], weight: f32| {
        let level = mean(band);
        if level > EPSILON { weight / level } else { 0.0 }
    };
    let [low_weight, mid_weight, high_weight] = ENVELOPE_BAND_WEIGHTS;
    let low = scale(&short.low, low_weight);
    let mid = scale(&short.mid, mid_weight);
    let high = scale(&short.high, high_weight);
    short
        .low
        .iter()
        .zip(&short.mid)
        .zip(&short.high)
        .map(|((l, m), h)| l * low + m * mid + h * high)
        .collect()
}

/// Tempo by autocorrelation, then beats by dynamic programming (Ellis 2007).
///
/// Each frame's score is its onset strength plus the best predecessor score
/// between half and twice a period back, minus `BEAT_TIGHTNESS` times the
/// squared log ratio of the gap to the period. The best chain ending in the
/// last period is the beat sequence, trimmed to the span where the envelope
/// shows activity. The tempo is then refit to the beats by least squares,
/// which pins it far finer than the envelope hop.
pub(super) fn track_beats(envelope: &[f32], hop_secs: f32) -> BeatTrack {
    let estimate = estimate_tempo(envelope, hop_secs);
    let (bpm, confidence) = estimate.map_or((DEFAULT_BPM, 0.0), |t| (t.bpm, t.confidence));
    let period = SECS_PER_MINUTE / (bpm * hop_secs);
    let strength = beat_strength(envelope, hop_secs);
    let hop = f64::from(hop_secs);
    let beats: Vec<f64> = dynamic_beats(&strength, period)
        .into_iter()
        .map(|frame| frame as f64 * hop)
        .collect();
    let beats = trim_to_activity(beats, envelope, hop, f64::from(period) * hop);
    BeatTrack {
        bpm: refit_bpm(&beats, bpm),
        confidence,
        beats,
    }
}

/// Envelope minus its local mean, half-wave rectified, over its deviation.
fn beat_strength(envelope: &[f32], hop_secs: f32) -> Vec<f32> {
    let radius = (ENVELOPE_MEAN_SECS / hop_secs).round().max(1.0) as usize;
    let mut prefix = Vec::with_capacity(envelope.len() + 1);
    prefix.push(0.0_f64);
    for value in envelope {
        let last = prefix.last().copied().unwrap_or(0.0);
        prefix.push(last + f64::from(*value));
    }
    let rectified: Vec<f32> = envelope
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let start = index.saturating_sub(radius);
            let end = (index + radius + 1).min(envelope.len());
            let sum =
                prefix.get(end).copied().unwrap_or(0.0) - prefix.get(start).copied().unwrap_or(0.0);
            let local = (sum / (end - start).max(1) as f64) as f32;
            (value - local).max(0.0)
        })
        .collect();
    let spread = (mean(&rectified.iter().map(|v| v * v).collect::<Vec<_>>())).sqrt();
    if spread <= EPSILON {
        return rectified;
    }
    rectified.into_iter().map(|value| value / spread).collect()
}

fn dynamic_beats(strength: &[f32], period: f32) -> Vec<usize> {
    if strength.is_empty() || !period.is_finite() || period < 1.0 {
        return Vec::new();
    }
    let min_lag = (period * BEAT_MIN_PERIODS).round().max(1.0) as usize;
    let max_lag = (period * BEAT_MAX_PERIODS).round().max(min_lag as f32) as usize;
    let penalty: Vec<f32> = (0..=max_lag)
        .map(|lag| BEAT_TIGHTNESS * (lag.max(1) as f32 / period).ln().powi(2))
        .collect();
    let mut score = vec![0.0_f32; strength.len()];
    let mut back: Vec<Option<usize>> = vec![None; strength.len()];
    for (frame, onset) in strength.iter().enumerate() {
        let mut best: Option<(usize, f32)> = None;
        for lag in min_lag..=max_lag.min(frame) {
            let from = frame - lag;
            let candidate = score.get(from).copied().unwrap_or(0.0)
                - penalty.get(lag).copied().unwrap_or(f32::MAX);
            if best.is_none_or(|(_, value)| candidate > value) {
                best = Some((from, candidate));
            }
        }
        if let Some(slot) = score.get_mut(frame) {
            *slot = onset + best.map_or(0.0, |(_, value)| value);
        }
        if let Some(slot) = back.get_mut(frame) {
            *slot = best.map(|(from, _)| from);
        }
    }
    let tail_start = strength.len().saturating_sub(period.ceil() as usize);
    let Some(mut frame) = (tail_start..strength.len()).max_by(|a, b| {
        score
            .get(*a)
            .copied()
            .unwrap_or(0.0)
            .total_cmp(&score.get(*b).copied().unwrap_or(0.0))
    }) else {
        return Vec::new();
    };
    let mut beats = vec![frame];
    while let Some(previous) = back.get(frame).copied().flatten() {
        beats.push(previous);
        frame = previous;
    }
    beats.reverse();
    beats
}

/// Drops beats in leading and trailing silence.
fn trim_to_activity(beats: Vec<f64>, envelope: &[f32], hop: f64, period_secs: f64) -> Vec<f64> {
    let threshold = BEAT_ACTIVE_FRACTION * quantile(envelope, PEAK_QUANTILE);
    if threshold <= EPSILON {
        return Vec::new();
    }
    let active = |(_, value): &(usize, &f32)| **value > threshold;
    let (Some((first, _)), Some((last, _))) = (
        envelope.iter().enumerate().find(active),
        envelope.iter().enumerate().rev().find(active),
    ) else {
        return Vec::new();
    };
    let start = first as f64 * hop - 0.5 * period_secs;
    let end = last as f64 * hop + 0.5 * period_secs;
    beats
        .into_iter()
        .filter(|time| (start..=end).contains(time))
        .collect()
}

/// Least-squares beat period, kept only when close to the first estimate.
fn refit_bpm(beats: &[f64], bpm: f32) -> f32 {
    if beats.len() < MIN_FIT_BEATS {
        return bpm;
    }
    let count = beats.len() as f64;
    let mean_index = (count - 1.0) / 2.0;
    let mean_time = beats.iter().sum::<f64>() / count;
    let (mut covariance, mut variance) = (0.0, 0.0);
    for (index, time) in beats.iter().enumerate() {
        let dx = index as f64 - mean_index;
        covariance += dx * (time - mean_time);
        variance += dx * dx;
    }
    if variance <= 0.0 || covariance <= 0.0 {
        return bpm;
    }
    let fitted = (f64::from(SECS_PER_MINUTE) * variance / covariance) as f32;
    if (fitted / bpm - 1.0).abs() <= BPM_FIT_MAX_CHANGE {
        fitted
    } else {
        bpm
    }
}

/// Onset and chroma evidence at every beat.
pub(super) fn beat_cues(
    short: &ShortFrames,
    beats: &[f64],
    chroma: &[Chroma],
    period: f64,
) -> BeatCues {
    let tolerance = BEAT_CUE_TOLERANCE * period;
    let peak = |values: &[f32], time: f64| {
        window_peak(values, short.hop_secs, time - tolerance, time + tolerance)
            .map_or(0.0, |(_, v)| v)
    };
    BeatCues {
        low: beats.iter().map(|t| peak(&short.low, *t)).collect(),
        snare: beats.iter().map(|t| peak(&short.noisy, *t)).collect(),
        chroma_change: chroma
            .iter()
            .enumerate()
            .map(|(index, now)| {
                index
                    .checked_sub(1)
                    .and_then(|i| chroma.get(i))
                    .map_or(0.0, |before| unit(1.0 - cosine(before, now)))
            })
            .collect(),
    }
}

/// Which beat index (0 to `beats_per_bar - 1`) starts the first bar, with a
/// 0 to 1 confidence.
///
/// Each phase scores chord changes and low hits on its bar starts, plus
/// noisy hits on its back beats (2 and 4) minus noisy hits on 1 and 3.
/// Four-on-the-floor kicks carry no phase, so snares settle 1 against 2 and
/// chord changes settle 1 against 3.
pub(super) fn downbeat_phase(cues: &BeatCues, beats_per_bar: usize) -> (usize, f32) {
    let beats = cues.low.len();
    if beats < beats_per_bar || beats_per_bar == 0 {
        return (0, 0.0);
    }
    let over_mean = |values: &[f32]| {
        let level = mean(values);
        values
            .iter()
            .map(|v| if level > EPSILON { v / level } else { 0.0 })
            .collect::<Vec<f32>>()
    };
    let (low, snare, change) = (
        over_mean(&cues.low),
        over_mean(&cues.snare),
        over_mean(&cues.chroma_change),
    );
    let scores: Vec<f32> = (0..beats_per_bar)
        .map(|phase| {
            (0..beats)
                .map(|beat| {
                    let position = (beat + beats_per_bar - phase) % beats_per_bar;
                    let at = |values: &[f32]| values.get(beat).copied().unwrap_or(0.0);
                    let back_beat = if position % 2 == 1 { 1.0 } else { -1.0 };
                    let downbeat = if position == 0 {
                        DOWNBEAT_CHROMA_WEIGHT * at(&change) + DOWNBEAT_LOW_WEIGHT * at(&low)
                    } else {
                        0.0
                    };
                    downbeat + DOWNBEAT_SNARE_WEIGHT * back_beat * at(&snare)
                })
                .sum::<f32>()
                / beats as f32
        })
        .collect();
    let mut order: Vec<usize> = (0..beats_per_bar).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let best = order.first().copied().unwrap_or(0);
    let second = order
        .get(1)
        .and_then(|i| scores.get(*i))
        .copied()
        .unwrap_or(0.0);
    let top = scores.get(best).copied().unwrap_or(0.0);
    let confidence = if top.abs() > EPSILON {
        unit((top - second) / top.abs())
    } else {
        0.0
    };
    (best, confidence)
}
